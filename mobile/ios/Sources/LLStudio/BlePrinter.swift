// Bluetooth LE label printers on iPhone, as the Android app drives them (Ble.kt): scan,
// connect, find the write characteristic of a known printer module, then send the job in
// MTU-sized writes. Dothantech printers grant packets on FF03 ("credits") and need a pause
// after each write of at most 180 bytes, or they drop the job.
import CoreBluetooth
import Foundation

enum PrinterLanguage: String, CaseIterable, Identifiable {
    case tspl, zpl, escpos, dothan, niimbot
    var id: String { rawValue }
    var label: String {
        switch self {
        case .tspl: return "TSPL (TSC, Xprinter, 4BARCODE, Munbyn…)"
        case .zpl: return "ZPL (Zebra)"
        case .escpos: return "ESC/POS (receipt and mini printers)"
        case .dothan: return "Dothantech (WePrint / Weida, Detonger)"
        case .niimbot: return "Niimbot (experimental)"
        }
    }
}

struct FoundPrinter: Identifiable, Hashable {
    let id: UUID
    let name: String
    let rssi: Int
    let printerLike: Bool
}

enum BleError: LocalizedError {
    case off, notConnected, noChannel, disconnected, stalled, busy
    var errorDescription: String? {
        switch self {
        case .off: return "Bluetooth is off or not allowed for LL Studio (Settings › LL Studio)."
        case .notConnected: return "Connect a printer first."
        case .noChannel: return "This device has no printer data channel LL Studio knows."
        case .disconnected: return "The printer disconnected."
        case .stalled: return "Printer acknowledgement timed out. Check the printed labels before retrying."
        case .busy: return "A printer operation is already in progress."
        }
    }
}

@MainActor
final class BlePrinter: NSObject, ObservableObject {
    /// (service, write characteristic) of common printer modules (the same list as Android).
    static let known: [(CBUUID, CBUUID)] = [
        ("FF00", "FF02"),
        ("49535343-FE7D-4AE5-8FA9-9FAFD205E455", "49535343-8841-43F4-A8D4-ECBE34729BB3"),
        ("18F0", "2AF1"),
        ("E7810A71-73AE-499D-8C15-FAA9AEF0C3F2", "BEF8D6C9-9C21-4C9E-B632-BD58C1009F9F"),
        ("6E400001-B5A3-F393-E0A9-E50E24DCCA9E", "6E400002-B5A3-F393-E0A9-E50E24DCCA9E"),
        ("FFE0", "FFE1"),
        ("FEE7", "FEC7"),
    ].map { (CBUUID(string: $0.0), CBUUID(string: $0.1)) }
    static let credits = CBUUID(string: "FF03")

    @Published var found: [FoundPrinter] = []
    @Published var scanning = false
    @Published var connected = false
    @Published private(set) var sending = false
    private(set) var connection = UUID()
    private var writeTimeout: Task<Void, Never>?
    @Published var name = ""
    @Published var progress: Double = 0
    @Published var language: PrinterLanguage = .tspl
    @Published var dpi = 203

    private var central: CBCentralManager!
    private var peripherals: [UUID: CBPeripheral] = [:]
    private var peripheral: CBPeripheral?
    private var channel: CBCharacteristic?
    private var creditCount = 0
    private var creditSeen = false
    private var connectWait: CheckedContinuation<Void, Error>?
    private var writeWait: CheckedContinuation<Void, Error>?

    override init() {
        super.init()
        central = CBCentralManager(delegate: self, queue: .main)
    }

    func scan() {
        guard central.state == .poweredOn else { return }
        found = []
        scanning = true
        central.scanForPeripherals(withServices: nil, options: [CBCentralManagerScanOptionAllowDuplicatesKey: false])
        Task { try? await Task.sleep(nanoseconds: 12_000_000_000); stopScan() }
    }

    func stopScan() {
        central.stopScan()
        scanning = false
    }

    func connect(_ printer: FoundPrinter) async throws {
        guard !sending, !connected, connectWait == nil else { throw BleError.busy }
        guard let p = peripherals[printer.id] else { throw BleError.notConnected }
        stopScan()
        connection = UUID()
        channel = nil
        creditSeen = false
        creditCount = 0
        peripheral = p
        p.delegate = self
        name = printer.name
        // Dothantech printers take their own language and pacing.
        if printer.name.uppercased().hasPrefix("DP") || printer.name.uppercased().contains("DETONGER") { language = .dothan }
        try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
            connectWait = c
            central.connect(p)
        }
        connected = true
    }

    private func finishWrite(_ error: Error?) {
        writeTimeout?.cancel()
        writeTimeout = nil
        let waiting = writeWait
        writeWait = nil
        if let error { waiting?.resume(throwing: error) } else { waiting?.resume() }
    }

    func disconnect() {
        finishWrite(BleError.disconnected)
        if let p = peripheral { central.cancelPeripheralConnection(p) }
        connected = false
        channel = nil
    }

    /// Sends a print job: paced and credit-controlled for Dothantech, as fast as the link
    /// allows otherwise.
    func send(_ job: Data) async throws {
        guard !sending else { throw BleError.busy }
        guard let p = peripheral, let target = channel, connected else { throw BleError.notConnected }
        sending = true
        defer {
            sending = false
            progress = 0
        }
        let paced = language == .dothan
        let mtu = p.maximumWriteValueLength(for: .withResponse)
        let chunk = paced ? min(max(mtu, 20), 180) : min(max(mtu, 20), 509)
        let usesCredits = target.service?.characteristics?.contains { $0.uuid == Self.credits } ?? false
        if usesCredits && !creditSeen {
            for _ in 0..<150 where !creditSeen { try await Task.sleep(nanoseconds: 10_000_000) }
        }
        var sent = 0
        progress = 0
        while sent < job.count {
            guard connected else { throw BleError.disconnected }
            if usesCredits && creditSeen {
                var waited = 0
                while creditCount <= 0 {
                    guard connected else { throw BleError.disconnected }
                    try await Task.sleep(nanoseconds: 2_000_000)
                    waited += 2
                    if waited > 15_000 { throw BleError.stalled }
                }
                creditCount -= 1
            }
            let end = min(sent + chunk, job.count)
            let part = job.subdata(in: sent..<end)
            try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
                writeWait = c
                writeTimeout = Task { @MainActor [weak self] in
                    do { try await Task.sleep(nanoseconds: 15_000_000_000) }
                    catch { return }
                    guard !Task.isCancelled, let self, self.writeWait != nil else { return }
                    self.finishWrite(BleError.stalled)
                    self.disconnect()
                }
                p.writeValue(part, for: target, type: .withResponse)
            }
            if paced { try await Task.sleep(nanoseconds: 15_000_000) }
            sent = end
            progress = Double(sent) / Double(job.count)
        }
    }
}

extension BlePrinter: CBCentralManagerDelegate, CBPeripheralDelegate {
    nonisolated func centralManagerDidUpdateState(_ central: CBCentralManager) {}

    nonisolated func centralManager(_ central: CBCentralManager, didDiscover peripheral: CBPeripheral, advertisementData: [String: Any], rssi RSSI: NSNumber) {
        let services = advertisementData[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID] ?? []
        let name = (advertisementData[CBAdvertisementDataLocalNameKey] as? String) ?? peripheral.name
        Task { @MainActor in
            guard let name, !name.isEmpty else { return }
            peripherals[peripheral.identifier] = peripheral
            let item = FoundPrinter(id: peripheral.identifier, name: name, rssi: RSSI.intValue, printerLike: services.contains { s in Self.known.contains { $0.0 == s } })
            if let i = found.firstIndex(where: { $0.id == item.id }) { found[i] = item } else { found.append(item) }
            found.sort { ($0.printerLike ? 0 : 1, -$0.rssi) < ($1.printerLike ? 0 : 1, -$1.rssi) }
        }
    }

    nonisolated func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
        peripheral.discoverServices(nil)
    }

    nonisolated func centralManager(_ central: CBCentralManager, didFailToConnect peripheral: CBPeripheral, error: Error?) {
        Task { @MainActor in
            connectWait?.resume(throwing: error ?? BleError.disconnected)
            connectWait = nil
        }
    }

    nonisolated func centralManager(_ central: CBCentralManager, didDisconnectPeripheral peripheral: CBPeripheral, error: Error?) {
        Task { @MainActor in
            guard peripheral === self.peripheral else { return }
            connected = false
            channel = nil
            finishWrite(BleError.disconnected)
            connectWait?.resume(throwing: BleError.disconnected)
            connectWait = nil
        }
    }

    nonisolated func peripheral(_ peripheral: CBPeripheral, didDiscoverServices error: Error?) {
        for s in peripheral.services ?? [] { peripheral.discoverCharacteristics(nil, for: s) }
    }

    nonisolated func peripheral(_ peripheral: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?) {
        Task { @MainActor in
            guard peripheral === self.peripheral, connectWait != nil else { return }
            for c in service.characteristics ?? [] {
                if c.uuid == Self.credits { peripheral.setNotifyValue(true, for: c) }
                if Self.known.contains(where: { $0.0 == service.uuid && $0.1 == c.uuid }) { channel = c }
            }
            let allDone = peripheral.services?.allSatisfy { $0.characteristics != nil } ?? false
            if allDone {
                if channel != nil { connectWait?.resume() } else { connectWait?.resume(throwing: BleError.noChannel) }
                connectWait = nil
            }
        }
    }

    nonisolated func peripheral(_ peripheral: CBPeripheral, didUpdateValueFor characteristic: CBCharacteristic, error: Error?) {
        guard let v = characteristic.value, v.count >= 2, v[0] == 1 else { return }
        // [1, n]: n more packets may be sent.
        let n = Int(v[1])
        Task { @MainActor in
            guard peripheral === self.peripheral, characteristic.uuid == Self.credits else { return }
            creditCount += n
            creditSeen = true
        }
    }

    nonisolated func peripheral(_ peripheral: CBPeripheral, didWriteValueFor characteristic: CBCharacteristic, error: Error?) {
        Task { @MainActor in
            guard peripheral === self.peripheral, characteristic === channel else { return }
            finishWrite(error)
        }
    }
}

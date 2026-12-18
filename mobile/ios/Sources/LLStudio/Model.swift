// The app's state: the account, the label library, the open label and the printer.
// Engine and account calls block, so they run on a background task and publish here.
import Foundation
import LLCore
import SwiftUI

struct LabelItem: Identifiable, Hashable {
    let id: String
    let name: String
    let size: String
}

struct Element: Identifiable, Hashable {
    let id: Int
    let kind: String
    var content: String
}

@MainActor
final class Model: ObservableObject {
    @Published var started = false
    @Published var message: String?
    @Published var busy = false

    // Account
    @Published var signedIn = false
    @Published var email = ""
    @Published var server = ""
    @Published var defaultServer = ""
    @Published var customServer = false
    @Published var lastSync: Date?

    // Library and the open label
    @Published var labels: [LabelItem] = []
    private var libraryQuery = ""
    @Published var openName = ""
    @Published var elements: [Element] = []
    @Published var preview: CGImage?
    @Published var pages = 1

    let printer = BlePrinter()

    func start() {
        guard !started else { return }
        let files = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("LL Studio")
        let cache = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("LL Studio")
        do {
            try Core.start(files: files, cache: cache)
            started = true
            Task { await refreshAccount(); await refreshLabels() }
        } catch {
            message = error.localizedDescription
        }
    }

    /// Runs blocking engine work off the main thread; errors become the message.
    func work<T>(_ what: @escaping @Sendable () throws -> T) async -> T? {
        busy = true
        defer { busy = false }
        do {
            return try await Task.detached { try what() }.value
        } catch {
            message = error.localizedDescription
            return nil
        }
    }

    // MARK: account

    func apply(status: Any?) {
        guard let s = status as? [String: Any] else { return }
        signedIn = s["signed_in"] as? Bool ?? false
        email = s["email"] as? String ?? ""
        server = s["server"] as? String ?? ""
        defaultServer = s["default_server"] as? String ?? ""
        customServer = s["custom_server"] as? Bool ?? false
        if let ms = s["last_sync"] as? Double, ms > 0 { lastSync = Date(timeIntervalSince1970: ms / 1000) }
    }

    func refreshAccount() async {
        apply(status: await work { try Core.cloud("status") })
    }

    func setServer(_ address: String) async {
        apply(status: await work { try Core.cloud("set_server", ["server": address]) })
    }

    func signIn(email: String, password: String, create: Bool) async {
        let device = deviceName()
        let status = await work { try Core.cloud(create ? "sign_up" : "sign_in", ["email": email, "password": password, "device": device]) }
        apply(status: status)
        if signedIn { await sync() }
    }

    func requestReset(email: String) async -> Bool {
        await work { try Core.cloud("request_reset", ["email": email]) } != nil
    }

    func resetPassword(email: String, code: String, password: String) async {
        let device = deviceName()
        apply(status: await work { try Core.cloud("reset_password", ["email": email, "code": code, "password": password, "device": device]) })
        if signedIn { await sync() }
    }

    func signOut() async {
        apply(status: await work { try Core.cloud("sign_out") })
    }

    func sync() async {
        if await work({ try Core.cloud("sync") }) != nil {
            message = "Synced"
            await refreshAccount()
            await refreshLabels()
        }
    }

    // Read just the changes since our last cursor while the app is active.
    // The Rust cloud lock serializes this with save, sign-out and manual sync.
    func receiveChanges() async {
        var nextFull = Date.distantPast
        var delay: UInt64 = 8
        while signedIn && !Task.isCancelled {
            let full = Date() >= nextFull
            do {
                let response = try await Task.detached {
                    try Core.cloud(full ? "sync" : "receive_changes")
                }.value
                guard !Task.isCancelled, signedIn else { return }
                if full { nextFull = Date().addingTimeInterval(300) }
                await applySync(response)
                delay = 8
            } catch {
                delay = min(120, delay * 2)
            }
            do { try await Task.sleep(nanoseconds: delay * 1_000_000_000) }
            catch { return }
        }
    }

    private func applySync(_ response: Any) async {
        guard let result = response as? [String: Any] else { return }
        if let ms = result["last_sync"] as? Double, ms > 0 {
            lastSync = Date(timeIntervalSince1970: ms / 1000)
        }
        if let problem = (result["problems"] as? [String])?.first { message = problem }
        if (result["changed"] as? [String])?.contains("template") == true {
            await refreshLabels(query: libraryQuery)
        }
    }

    // MARK: labels

    func refreshLabels(query: String = "") async {
        libraryQuery = query
        guard let list = await work({ try Core.engine("list", ["query": query]) }) as? [[String: Any]] else { return }
        labels = list.map { item in
            let w = item["width"] as? Double ?? 0
            let h = item["height"] as? Double ?? 0
            return LabelItem(id: item["id"] as? String ?? "", name: item["name"] as? String ?? "Label", size: "\(Int(w)) × \(Int(h)) mm")
        }
    }

    func create(width: Double, height: Double, name: String) async {
        apply(info: await work { try Core.engine("create", ["width": width, "height": height, "name": name]) })
        await render()
    }

    func open(_ label: LabelItem) async {
        apply(info: await work { try Core.engine("open", ["id": label.id]) })
        await render()
    }

    func apply(info: Any?) {
        guard let i = info as? [String: Any] else { return }
        openName = i["name"] as? String ?? ""
        pages = i["pages"] as? Int ?? 1
        let list = i["elements"] as? [[String: Any]] ?? []
        elements = list.enumerated().map { index, e in
            Element(id: index, kind: e["kind"] as? String ?? "", content: e["content"] as? String ?? "")
        }
    }

    func setText(_ element: Element, _ text: String) async -> Bool {
        guard await work({ try Core.engine("update", ["index": element.id, "patch": ["content": text]]) }) as? Bool == true else {
            message = "The text could not be applied. Check the label and try again."
            return false
        }
        if let i = elements.firstIndex(where: { $0.id == element.id }) { elements[i].content = text }
        await render()
        return true
    }

    func save() async {
        guard let id = await work({ try Core.engine("save") }) as? String else { return }
        message = "Saved"
        await refreshLabels(query: libraryQuery)
        guard signedIn else { return }
        do {
            let response = try await Task.detached {
                try Core.cloud("sync_label", ["id": id])
            }.value
            await applySync(response)
        } catch {
            message = "Saved on this device. Sync will retry."
        }
    }

    func render(page: Int = 0) async {
        guard let p = await work({ try Core.render(page: page, dpi: 203) }) else { return }
        preview = image(p)
    }

    // MARK: printing

    func print(copies: Int) async {
        guard printer.connected else {
            message = "Connect a printer first (Printers)"
            return
        }
        let options: [String: Any] = [
            "language": printer.language.rawValue, "dpi": printer.dpi, "copies": copies,
            "pages": Array(0..<max(pages, 1)), "flip": false, "alignment": false,
        ]
        guard let job = await work({ try Core.printJob(options) }) else { return }
        do {
            try await printer.send(job)
            message = "Sent to \(printer.name)"
        } catch {
            message = error.localizedDescription
        }
    }
}

func deviceName() -> String {
    #if os(iOS)
    return UIDevice.current.name
    #else
    return Host.current().localizedName ?? "Mac"
    #endif
}

/// RGBA pixels as an image for SwiftUI.
func image(_ page: Page) -> CGImage? {
    guard let provider = CGDataProvider(data: page.rgba as CFData) else { return nil }
    return CGImage(
        width: page.width, height: page.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: page.width * 4,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
        provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent
    )
}

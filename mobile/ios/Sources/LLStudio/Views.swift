// LL Studio for iPhone: labels, a simple editor with a live preview, printers and the
// account (LL Studio Cloud or your own server).
import LLCore
import SwiftUI

@main
struct LLStudioApp: App {
    @StateObject private var model = Model()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            TabView {
                LabelsView().tabItem { Label("Labels", systemImage: "tag") }
                PrintersView().tabItem { Label("Printers", systemImage: "printer") }
                AccountView().tabItem { Label("Account", systemImage: "person.crop.circle") }
            }
            .environmentObject(model)
            .environmentObject(model.printer)
            .task { model.start() }
            .task(id: phase == .active && model.signedIn) {
                if phase == .active && model.signedIn { await model.receiveChanges() }
            }
            .alert(model.message ?? "", isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })) {
                Button("OK", role: .cancel) {}
            }
        }
    }
}

struct LabelsView: View {
    @EnvironmentObject var model: Model
    @State private var query = ""
    @State private var creating = false

    var body: some View {
        NavigationStack {
            List(model.labels) { label in
                NavigationLink(value: label) {
                    VStack(alignment: .leading) {
                        Text(label.name).font(.headline)
                        Text(label.size).font(.caption).foregroundStyle(.secondary)
                    }
                }
            }
            .overlay { if model.labels.isEmpty { ContentUnavailableHint() } }
            .searchable(text: $query)
            .onChange(of: query) { q in Task { await model.refreshLabels(query: q) } }
            .refreshable { if model.signedIn { await model.sync() } else { await model.refreshLabels() } }
            .navigationTitle("Labels")
            .navigationDestination(for: LabelItem.self) { label in EditorView(label: label) }
            .toolbar { Button { creating = true } label: { Image(systemName: "plus") } }
            .sheet(isPresented: $creating) { NewLabelView() }
        }
    }
}

struct ContentUnavailableHint: View {
    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: "tag").font(.largeTitle).foregroundStyle(.secondary)
            Text("No labels yet").font(.headline)
            Text("Make one with +, or sign in to bring your labels from your PC.").font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding()
    }
}

struct NewLabelView: View {
    @EnvironmentObject var model: Model
    @Environment(\.dismiss) private var dismiss
    @State private var name = "New label"
    @State private var width = 50.0
    @State private var height = 30.0

    var body: some View {
        NavigationStack {
            Form {
                TextField("Name", text: $name)
                Stepper("Width \(Int(width)) mm", value: $width, in: 10...200, step: 5)
                Stepper("Height \(Int(height)) mm", value: $height, in: 10...300, step: 5)
            }
            .navigationTitle("New label")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Create") {
                        Task {
                            await model.withDocument {
                                guard await model.create(width: width, height: height, name: name) else { return }
                                if await model.save() { dismiss() }
                            }
                        }
                    }
                }
            }
        }
        .disabled(model.documentBusy)
        .interactiveDismissDisabled(model.documentBusy)
    }
}

struct EditorView: View {
    let label: LabelItem
    @Environment(\.dismiss) private var dismiss
    @State private var loaded = false
    @EnvironmentObject var model: Model
    @EnvironmentObject var printer: BlePrinter
    @State private var copies = 1
    @State private var edits: [Int: String] = [:]

    @MainActor
    private func submit(_ action: @escaping @MainActor () async -> Void) {
        guard loaded else { return }
        Task {
            await model.withDocument {
                if await commitText(), !Task.isCancelled { await action() }
            }
        }
    }

    private func commitText() async -> Bool {
        for element in model.elements {
            if let text = edits[element.id], text != element.content {
                guard await model.setText(element, text) else { return false }
            }
        }
        return true
    }

    var body: some View {
        Form {
            Section {
                if loaded, let image = model.preview {
                    Image(decorative: image, scale: 1).resizable().interpolation(.none).scaledToFit()
                        .accessibilityLabel("Preview of \(model.openName)")
                } else {
                    ProgressView()
                }
            }
            Section("Text") {
                ForEach((loaded ? model.elements : []).filter { ["Text", "ArcText", "Barcode", "Qr"].contains($0.kind) }) { element in
                    TextField(element.kind, text: Binding(
                        get: { edits[element.id] ?? element.content },
                        set: { edits[element.id] = $0 }
                    ), axis: .vertical)
                    .onSubmit { submit {} }
                    .submitLabel(.done)
                }
            }
            Section("Print") {
                Stepper("Copies: \(copies)", value: $copies, in: 1...999)
                Button {
                    submit { await model.print(copies: copies) }
                } label: {
                    Label(printer.connected ? "Print on \(printer.name)" : "Print (connect a printer first)", systemImage: "printer")
                }
                .disabled(model.busy)
                if printer.progress > 0 && printer.progress < 1 { ProgressView(value: printer.progress) }
            }
        }
        .disabled(!loaded || model.documentBusy)
        .navigationTitle(loaded ? model.openName : label.name)
        #if os(iOS)
        .navigationBarBackButtonHidden(model.documentBusy)
        #endif
        .task(id: label.id) {
            loaded = false
            edits.removeAll()
            await model.withDocument { loaded = await model.open(label) }
            if !loaded && !Task.isCancelled { dismiss() }
        }
        .toolbar {
            Button("Save") { submit { _ = await model.save() } }
                .disabled(!loaded || model.documentBusy || model.busy)
        }
    }
}

struct PrintersView: View {
    @EnvironmentObject var printer: BlePrinter
    @EnvironmentObject var model: Model

    var body: some View {
        NavigationStack {
            Form {
                if printer.connected {
                    Section("Connected") {
                        Text(printer.name).font(.headline)
                        Picker("Language", selection: $printer.language) {
                            ForEach(PrinterLanguage.allCases) { Text($0.label).tag($0) }
                        }
                        Picker("Resolution", selection: $printer.dpi) {
                            Text("203 dpi").tag(203)
                            Text("300 dpi").tag(300)
                        }
                        Button("Disconnect", role: .destructive) { printer.disconnect() }
                    }
                }
                Section("Nearby Bluetooth printers") {
                    Button(printer.scanning ? "Searching…" : "Search") { printer.scan() }.disabled(printer.scanning)
                    ForEach(printer.found) { p in
                        Button {
                            Task {
                                do { try await printer.connect(p) } catch { model.message = error.localizedDescription }
                            }
                        } label: {
                            HStack {
                                Text(p.name)
                                Spacer()
                                if p.printerLike { Image(systemName: "printer").foregroundStyle(.secondary) }
                            }
                        }
                    }
                }
            }
            .disabled(model.documentBusy || printer.sending)
            .navigationTitle("Printers")
        }
    }
}

struct AccountView: View {
    @EnvironmentObject var model: Model
    @State private var email = ""
    @State private var password = ""
    @State private var creating = false
    @State private var ownServer = false
    @State private var address = ""
    @State private var resetting = 0
    @State private var code = ""

    var body: some View {
        NavigationStack {
            Form {
                if model.signedIn {
                    Section {
                        Text(model.email).font(.headline)
                        Text(model.server).font(.caption).foregroundStyle(.secondary)
                        if let last = model.lastSync { Text("Last synced \(last.formatted(.relative(presentation: .named)))").foregroundStyle(.secondary) }
                        Button("Sync now") { Task { await model.sync() } }
                        Button("Sign out", role: .destructive) { Task { await model.signOut() } }
                    }
                } else {
                    Section("Server") {
                        if !model.defaultServer.isEmpty {
                            Picker("Server", selection: $ownServer) {
                                Text("LL Studio Cloud").tag(false)
                                Text("Your own server").tag(true)
                            }
                            .pickerStyle(.segmented)
                            .onChange(of: ownServer) { own in if !own { Task { await model.setServer("") } } }
                        }
                        if ownServer || model.defaultServer.isEmpty {
                            HStack {
                                TextField("192.168.1.20:3210", text: $address)
                                #if os(iOS)
                                .textInputAutocapitalization(.never).keyboardType(.URL)
                                #endif
                                .autocorrectionDisabled()
                                Button("Use") { Task { await model.setServer(address) } }.disabled(address.isEmpty)
                            }
                            Text(model.server.isEmpty ? "Run your own LL Studio server, then enter its address." : "Signing in to \(model.server)")
                                .font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    Section(resetting > 0 ? "Reset your password" : (creating ? "Create an account" : "Sign in")) {
                        TextField("Email", text: $email)
                                #if os(iOS)
                                .textInputAutocapitalization(.never).keyboardType(.emailAddress)
                                #endif
                                .autocorrectionDisabled()
                        if resetting == 1 {
                            Button("Email me a code") { Task { if await model.requestReset(email: email) { resetting = 2 } } }
                        } else if resetting == 2 {
                            TextField("Code from the email", text: $code)
                                #if os(iOS)
                                .keyboardType(.numberPad)
                                #endif

                            SecureField("New password", text: $password)
                            Button("Set password and sign in") { Task { await model.resetPassword(email: email, code: code, password: password); resetting = 0 } }
                                .disabled(code.count < 6 || password.count < 8)
                        } else {
                            SecureField("Password", text: $password)
                            Button(creating ? "Create account" : "Sign in") { Task { await model.signIn(email: email, password: password, create: creating) } }
                                .disabled(!email.contains("@") || password.count < (creating ? 8 : 1) || model.busy)
                        }
                    }
                    Section {
                        Button(creating ? "I already have an account" : "New here? Create an account") { creating.toggle(); resetting = 0 }
                        if !creating { Button(resetting > 0 ? "Back to sign in" : "Forgot your password?") { resetting = resetting > 0 ? 0 : 1 } }
                    }
                }
            }
            .navigationTitle("Account")
            .onAppear { ownServer = model.customServer; address = model.customServer ? model.server : "" }
        }
    }
}

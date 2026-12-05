// LL Studio for iPhone: labels, a simple editor with a live preview, printers and the
// account (LL Studio Cloud or your own server).
import LLCore
import SwiftUI

@main
struct LLStudioApp: App {
    @StateObject private var model = Model()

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
            .navigationDestination(for: LabelItem.self) { label in EditorView().task { await model.open(label) } }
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
    @State private var open = false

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
                            await model.create(width: width, height: height, name: name)
                            await model.save()
                            dismiss()
                        }
                    }
                }
            }
        }
    }
}

struct EditorView: View {
    @EnvironmentObject var model: Model
    @EnvironmentObject var printer: BlePrinter
    @State private var copies = 1

    var body: some View {
        Form {
            Section {
                if let image = model.preview {
                    Image(decorative: image, scale: 1).resizable().interpolation(.none).scaledToFit()
                        .accessibilityLabel("Preview of \(model.openName)")
                } else {
                    ProgressView()
                }
            }
            Section("Text") {
                ForEach(model.elements.filter { ["Text", "ArcText", "Barcode", "Qr"].contains($0.kind) }) { element in
                    ElementField(element: element)
                }
            }
            Section("Print") {
                Stepper("Copies: \(copies)", value: $copies, in: 1...999)
                Button {
                    Task { await model.print(copies: copies) }
                } label: {
                    Label(printer.connected ? "Print on \(printer.name)" : "Print (connect a printer first)", systemImage: "printer")
                }
                .disabled(model.busy)
                if printer.progress > 0 && printer.progress < 1 { ProgressView(value: printer.progress) }
            }
        }
        .navigationTitle(model.openName)
        .toolbar { Button("Save") { Task { await model.save() } } }
    }
}

struct ElementField: View {
    @EnvironmentObject var model: Model
    let element: Element
    @State private var text = ""

    var body: some View {
        TextField(element.kind, text: $text, axis: .vertical)
            .onAppear { text = element.content }
            .onSubmit { Task { await model.setText(element, text) } }
            .submitLabel(.done)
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
                                TextField("192.168.1.20:3210", text: $address).textInputAutocapitalization(.never).keyboardType(.URL).autocorrectionDisabled()
                                Button("Use") { Task { await model.setServer(address) } }.disabled(address.isEmpty)
                            }
                            Text(model.server.isEmpty ? "Run your own LL Studio server, then enter its address." : "Signing in to \(model.server)")
                                .font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    Section(resetting > 0 ? "Reset your password" : (creating ? "Create an account" : "Sign in")) {
                        TextField("Email", text: $email).textInputAutocapitalization(.never).keyboardType(.emailAddress).autocorrectionDisabled()
                        if resetting == 1 {
                            Button("Email me a code") { Task { if await model.requestReset(email: email) { resetting = 2 } } }
                        } else if resetting == 2 {
                            TextField("Code from the email", text: $code).keyboardType(.numberPad)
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

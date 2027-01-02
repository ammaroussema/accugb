import SwiftUI
import UniformTypeIdentifiers

struct BinaryDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.data] }
    var data: Data

    init(data: Data) {
        self.data = data
    }

    init(configuration: ReadConfiguration) throws {
        self.data = configuration.file.regularFileContents ?? Data()
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}

struct ContentView: View {
    @StateObject private var engine = EmulatorEngine()
    @Environment(\.scenePhase) private var scenePhase
    @State private var showRomPicker = false
    @State private var showSavImport = false
    @State private var showBessImport = false
    @State private var showCamImport = false
    @State private var showExporter = false
    @State private var exportDoc = BinaryDocument(data: Data())
    @State private var exportName = "accugb.sav"

    private let uiFont = Font.custom("Early Gameboy", size: 10)
    private let models = [
        "Auto", "DMG", "DMG-0", "MGB", "SGB", "SGB2",
        "CGB", "CGB-0", "CGB-E", "AGB", "AGB-0"
    ]

    var body: some View {
        let theme = AccuThemes.get(engine.themeIndex)
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Button("OPEN") { showRomPicker = true }
                Button(engine.isPaused ? "PLAY" : "PAUSE") { engine.togglePause() }
                    .disabled(!engine.hasRom)
                Button("RST") { engine.reset() }
                    .disabled(!engine.hasRom)
                Menu("SAV") {
                    ForEach(1...4, id: \.self) { slot in
                        Button("Save Slot \(slot)") { engine.saveStateSlot(slot) }
                        Button("Load Slot \(slot)") { engine.loadStateSlot(slot) }
                    }
                    Divider()
                    Button("Export .sav") {
                        if let data = engine.exportSramData() {
                            exportDoc = BinaryDocument(data: data)
                            exportName = "accugb.sav"
                            showExporter = true
                        }
                    }
                    Button("Import .sav") { showSavImport = true }
                    Button("Export BESS") {
                        if let data = engine.exportBessData() {
                            exportDoc = BinaryDocument(data: data)
                            exportName = "accugb.bess"
                            showExporter = true
                        }
                    }
                    Button("Import BESS") { showBessImport = true }
                }
                .disabled(!engine.hasRom)
                Menu("OPT") {
                    Picker("Theme", selection: $engine.themeIndex) {
                        ForEach(0..<AccuThemes.labels.count, id: \.self) { i in
                            Text(AccuThemes.labels[i]).tag(i)
                        }
                    }
                    .onChange(of: engine.themeIndex) { _, _ in engine.savePrefs() }
                    Picker("Model", selection: $engine.hardwareMode) {
                        ForEach(0..<models.count, id: \.self) { i in
                            Text(models[i]).tag(i)
                        }
                    }
                    .onChange(of: engine.hardwareMode) { _, _ in
                        engine.savePrefs()
                        engine.reloadCurrentRom()
                    }
                    Picker("Boot", selection: $engine.bootMode) {
                        Text("Boot ROM").tag(1)
                        Text("Skip Boot").tag(0)
                    }
                    .onChange(of: engine.bootMode) { _, _ in
                        engine.savePrefs()
                        engine.reloadCurrentRom()
                    }
                    Picker("Shader", selection: $engine.shaderPreset) {
                        Text("Off").tag(0)
                        Text("Dot-Matrix").tag(1)
                        Text("GBC Subpx").tag(2)
                        Text("CRT").tag(3)
                    }
                    .onChange(of: engine.shaderPreset) { _, _ in engine.savePrefs() }
                    Toggle("Integer Scale", isOn: $engine.integerScale)
                        .onChange(of: engine.integerScale) { _, _ in engine.savePrefs() }
                    Toggle("SGB Border", isOn: $engine.sgbBorder)
                        .onChange(of: engine.sgbBorder) { _, _ in engine.applyVideoSettings() }
                    Picker("GBC Color", selection: $engine.gbcColor) {
                        Text("Raw").tag(0)
                        Text("BGB 1.5").tag(1)
                        Text("BGB 1.6").tag(2)
                        Text("GBC").tag(3)
                    }
                    .onChange(of: engine.gbcColor) { _, _ in engine.applyVideoSettings() }
                    Picker("High-Pass", selection: $engine.highpassMode) {
                        Text("Accurate").tag(0)
                        Text("Preserve").tag(1)
                        Text("Off").tag(2)
                    }
                    .onChange(of: engine.highpassMode) { _, _ in engine.applyVideoSettings() }
                    Button("Next DMG Palette") {
                        engine.gbPalette = (engine.gbPalette + 1) % 13
                        engine.applyVideoSettings()
                    }
                    Button("Next Frame Blend") {
                        engine.frameBlend = (engine.frameBlend + 1) % 8
                        engine.applyVideoSettings()
                    }
                    Toggle("WorkBoy Serial", isOn: $engine.workboyEnabled)
                        .onChange(of: engine.workboyEnabled) { _, _ in engine.applyVideoSettings() }
                    Divider()
                    Button("Pocket Camera Image") { showCamImport = true }
                        .disabled(!engine.hasRom)
                    Button("Export Last Print (\(engine.printCount))") {
                        if let png = engine.lastPrintData() {
                            exportDoc = BinaryDocument(data: png)
                            exportName = "accugb-print-\(engine.printCount).png"
                            showExporter = true
                        }
                    }
                    .disabled(engine.printCount == 0)
                }
                Spacer()
            }
            .font(uiFont)
            .foregroundColor(theme.text)
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(theme.chrome)

            ZStack {
                theme.bg
                MetalScreenView(engine: engine)
                TouchControlsView { btn, pressed in
                    engine.setButton(btn, pressed: pressed)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            HStack {
                Text(engine.titleText)
                    .lineLimit(1)
                    .truncationMode(.tail)
                Spacer()
                Text(engine.statusText)
            }
            .font(uiFont)
            .foregroundColor(theme.muted)
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(theme.chrome)
        }
        .background(theme.bg)
        .fileImporter(isPresented: $showRomPicker, allowedContentTypes: [.data, .zip]) { result in
            if case .success(let url) = result {
                engine.loadRom(from: url)
            }
        }
        .fileImporter(isPresented: $showSavImport, allowedContentTypes: [.data]) { result in
            if case .success(let url) = result {
                engine.importSram(from: url)
            }
        }
        .fileImporter(isPresented: $showBessImport, allowedContentTypes: [.data]) { result in
            if case .success(let url) = result {
                engine.importBess(from: url)
            }
        }
        .fileImporter(isPresented: $showCamImport, allowedContentTypes: [.image]) { result in
            if case .success(let url) = result {
                engine.importCameraImage(from: url)
            }
        }
        .fileExporter(
            isPresented: $showExporter,
            document: exportDoc,
            contentType: .data,
            defaultFilename: exportName
        ) { _ in }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background || phase == .inactive {
                engine.pauseForBackground()
            }
        }
    }
}

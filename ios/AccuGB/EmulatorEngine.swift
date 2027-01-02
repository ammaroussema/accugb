import AVFoundation
import CoreMotion
import CryptoKit
import Foundation
import GameController
import UIKit

final class EmulatorEngine: ObservableObject {
    @Published var titleText: String = "AccuGB 1.0.4"
    @Published var statusText: String = "READY"
    @Published var isPaused: Bool = false
    @Published var hasRom: Bool = false
    @Published var themeIndex: Int = 0
    @Published var hardwareMode: Int = 0
    @Published var bootMode: Int = 1
    @Published var shaderPreset: Int = 0
    @Published var integerScale: Bool = true
    @Published var sgbBorder: Bool = false
    @Published var gbPalette: Int = 0
    @Published var gbcColor: Int = 3
    @Published var frameBlend: Int = 0
    @Published var highpassMode: Int = 0
    @Published var workboyEnabled: Bool = false
    @Published var printCount: Int = 0

    private let defaults = UserDefaults.standard
    private let coreLock = NSLock()
    private let frameLock = NSLock()
    private let audioLock = NSLock()
    private let motionManager = CMMotionManager()
    private let rumbleFeedback = UIImpactFeedbackGenerator(style: .medium)
    private var lastRumble = false

    private var handle: OpaquePointer?
    private var currentRomData: Data?
    private var currentRomName: String = ""
    private var romHash: String = ""
    private var running = false
    private var emuThread: Thread?
    private var lastPrintPng: Data?

    private var framePixels = [UInt8](repeating: 0, count: 256 * 224 * 4)
    private var frameW = 160
    private var frameH = 144
    private var frameGeneration: UInt64 = 0

    private var audioEngine: AVAudioEngine?
    private var sourceNode: AVAudioSourceNode?
    private let audioCapacity = 16384 * 2
    private var audioRing: [Float]
    private var audioRead = 0
    private var audioWrite = 0
    private var audioCount = 0

    init() {
        audioRing = [Float](repeating: 0, count: 16384 * 2)
        loadPrefs()
        setupControllerObservers()
        setupAudioSessionObservers()
    }

    deinit {
        stop()
        flushSram()
        coreLock.lock()
        if let h = handle {
            accugb_free(h)
            handle = nil
        }
        coreLock.unlock()
    }

    private func loadPrefs() {
        themeIndex = defaults.integer(forKey: "themeIndex")
        hardwareMode = defaults.integer(forKey: "hardwareMode")
        bootMode = defaults.object(forKey: "bootMode") as? Int ?? 1
        shaderPreset = defaults.integer(forKey: "shaderPreset")
        integerScale = defaults.object(forKey: "integerScale") as? Bool ?? true
        sgbBorder = defaults.bool(forKey: "sgbBorder")
        gbPalette = defaults.integer(forKey: "gbPalette")
        gbcColor = defaults.object(forKey: "gbcColor") as? Int ?? 3
        frameBlend = defaults.integer(forKey: "frameBlend")
        highpassMode = defaults.integer(forKey: "highpassMode")
        workboyEnabled = defaults.bool(forKey: "workboyEnabled")
    }

    func savePrefs() {
        defaults.set(themeIndex, forKey: "themeIndex")
        defaults.set(hardwareMode, forKey: "hardwareMode")
        defaults.set(bootMode, forKey: "bootMode")
        defaults.set(shaderPreset, forKey: "shaderPreset")
        defaults.set(integerScale, forKey: "integerScale")
        defaults.set(sgbBorder, forKey: "sgbBorder")
        defaults.set(gbPalette, forKey: "gbPalette")
        defaults.set(gbcColor, forKey: "gbcColor")
        defaults.set(frameBlend, forKey: "frameBlend")
        defaults.set(highpassMode, forKey: "highpassMode")
        defaults.set(workboyEnabled, forKey: "workboyEnabled")
    }

    func loadRom(from url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed {
                url.stopAccessingSecurityScopedResource()
            }
        }
        guard let data = try? Data(contentsOf: url), !data.isEmpty else {
            DispatchQueue.main.async {
                self.statusText = "LOAD FAILED"
            }
            return
        }
        loadRomData(data, fallbackName: url.deletingPathExtension().lastPathComponent)
    }

    func reloadCurrentRom() {
        guard let data = currentRomData else { return }
        loadRomData(data, fallbackName: currentRomName)
    }

    private func loadRomData(_ data: Data, fallbackName: String) {
        stop()
        flushSram()

        let hash = sha256Short(data)
        let newHandle = data.withUnsafeBytes { raw -> OpaquePointer? in
            guard let base = raw.bindMemory(to: UInt8.self).baseAddress else { return nil }
            return accugb_new(base, data.count, UInt8(hardwareMode), UInt8(bootMode))
        }
        guard let created = newHandle else {
            DispatchQueue.main.async {
                self.statusText = "BAD ROM"
            }
            return
        }

        let sampleRate = 48000
        accugb_set_sample_rate(created, UInt32(sampleRate))
        accugb_set_gb_palette(created, UInt8(gbPalette))
        accugb_set_gbc_color_correction(created, UInt8(gbcColor))
        accugb_set_frame_blend(created, UInt8(frameBlend))
        accugb_set_highpass_mode(created, UInt8(highpassMode))
        accugb_set_sgb_border(created, sgbBorder)
        accugb_set_workboy_enabled(created, workboyEnabled)

        let savUrl = docsUrl(for: "\(hash).sav")
        if let savData = try? Data(contentsOf: savUrl), !savData.isEmpty {
            savData.withUnsafeBytes { raw in
                if let base = raw.bindMemory(to: UInt8.self).baseAddress {
                    accugb_load_sram(created, base, savData.count)
                }
            }
        }

        var len: Int = 0
        var title = fallbackName.isEmpty ? "UNTITLED" : fallbackName
        if let titlePtr = accugb_title(created, &len), len > 0 {
            let bytes = Data(bytes: titlePtr, count: len)
            accugb_buffer_free(titlePtr, len)
            if let t = String(data: bytes, encoding: .utf8), !t.isEmpty {
                title = t
            }
        }

        coreLock.lock()
        if let old = handle {
            accugb_free(old)
        }
        handle = created
        currentRomData = data
        currentRomName = title
        romHash = hash
        coreLock.unlock()

        DispatchQueue.main.async {
            self.titleText = "AccuGB 1.0.4: \(title)"
            self.statusText = "RUNNING"
            self.isPaused = false
            self.hasRom = true
        }

        start(sampleRate: Double(sampleRate))
    }

    func togglePause() {
        isPaused.toggle()
        if isPaused {
            flushSram()
            clearAudio()
            statusText = "PAUSED"
        } else {
            statusText = "RUNNING"
        }
    }

    func pauseForBackground() {
        if hasRom {
            isPaused = true
            clearAudio()
            flushSram()
            statusText = "PAUSED"
        }
    }

    func reset() {
        coreLock.lock()
        if let h = handle {
            accugb_reset(h)
        }
        coreLock.unlock()
        applyVideoSettings()
        clearAudio()
    }

    func setButton(_ button: Int, pressed: Bool) {
        coreLock.lock()
        if let h = handle {
            accugb_set_button(h, UInt8(button), pressed)
        }
        coreLock.unlock()
    }

    func applyVideoSettings() {
        savePrefs()
        coreLock.lock()
        if let h = handle {
            accugb_set_gb_palette(h, UInt8(gbPalette))
            accugb_set_gbc_color_correction(h, UInt8(gbcColor))
            accugb_set_frame_blend(h, UInt8(frameBlend))
            accugb_set_highpass_mode(h, UInt8(highpassMode))
            accugb_set_sgb_border(h, sgbBorder)
            accugb_set_workboy_enabled(h, workboyEnabled)
            accugb_redraw(h)
        }
        coreLock.unlock()
    }

    func saveStateSlot(_ slot: Int) {
        guard !romHash.isEmpty else { return }
        coreLock.lock()
        guard let h = handle else {
            coreLock.unlock()
            return
        }
        var len: Int = 0
        guard let ptr = accugb_save_state(h, &len), len > 0 else {
            coreLock.unlock()
            return
        }
        let data = Data(bytes: ptr, count: len)
        accugb_buffer_free(ptr, len)
        coreLock.unlock()

        try? data.write(to: docsUrl(for: "\(romHash).slot\(slot)"))
        DispatchQueue.main.async {
            self.statusText = "SAVED \(slot)"
        }
    }

    func loadStateSlot(_ slot: Int) {
        guard !romHash.isEmpty else { return }
        let url = docsUrl(for: "\(romHash).slot\(slot)")
        guard let data = try? Data(contentsOf: url), !data.isEmpty else {
            DispatchQueue.main.async {
                self.statusText = "SLOT \(slot) EMPTY"
            }
            return
        }
        var ok = false
        coreLock.lock()
        if let h = handle {
            ok = data.withUnsafeBytes { raw -> Bool in
                guard let base = raw.bindMemory(to: UInt8.self).baseAddress else { return false }
                return accugb_load_state(h, base, data.count)
            }
        }
        coreLock.unlock()
        if ok {
            clearAudio()
            DispatchQueue.main.async {
                self.statusText = "LOADED \(slot)"
            }
        }
    }

    func exportSramData() -> Data? {
        coreLock.lock()
        defer { coreLock.unlock() }
        guard let h = handle else { return nil }
        var len: Int = 0
        guard let ptr = accugb_save_sram(h, &len), len > 0 else { return nil }
        let data = Data(bytes: ptr, count: len)
        accugb_buffer_free(ptr, len)
        return data
    }

    func importSram(from url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: url), !data.isEmpty else { return }
        coreLock.lock()
        if let h = handle {
            data.withUnsafeBytes { raw in
                if let base = raw.bindMemory(to: UInt8.self).baseAddress {
                    accugb_load_sram(h, base, data.count)
                }
            }
        }
        coreLock.unlock()
        if !romHash.isEmpty {
            try? data.write(to: docsUrl(for: "\(romHash).sav"))
        }
        DispatchQueue.main.async {
            self.statusText = "IMPORTED SAV"
        }
    }

    func exportBessData() -> Data? {
        coreLock.lock()
        defer { coreLock.unlock() }
        guard let h = handle else { return nil }
        var len: Int = 0
        guard let ptr = accugb_export_bess(h, &len), len > 0 else { return nil }
        let data = Data(bytes: ptr, count: len)
        accugb_buffer_free(ptr, len)
        return data
    }

    func importBess(from url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: url), !data.isEmpty else { return }
        var ok = false
        coreLock.lock()
        if let h = handle {
            ok = data.withUnsafeBytes { raw -> Bool in
                guard let base = raw.bindMemory(to: UInt8.self).baseAddress else { return false }
                return accugb_import_bess(h, base, data.count)
            }
        }
        coreLock.unlock()
        DispatchQueue.main.async {
            self.statusText = ok ? "IMPORTED BESS" : "INVALID BESS"
        }
    }

    func importCameraImage(from url: URL) {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: url),
              let image = UIImage(data: data),
              let cg = image.cgImage else { return }
        let w = 128
        let h = 120
        var rgba = [UInt8](repeating: 0, count: w * h * 4)
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: &rgba,
            width: w,
            height: h,
            bitsPerComponent: 8,
            bytesPerRow: w * 4,
            space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        var gray = [UInt8](repeating: 0, count: w * h)
        for i in 0..<(w * h) {
            let p = i * 4
            let luma = Double(rgba[p]) * 0.299 + Double(rgba[p + 1]) * 0.587 + Double(rgba[p + 2]) * 0.114
            gray[i] = UInt8(max(0, min(255, luma)))
        }
        coreLock.lock()
        if let hdl = handle {
            gray.withUnsafeBytes { raw in
                if let base = raw.bindMemory(to: UInt8.self).baseAddress {
                    accugb_set_camera_frame(hdl, base, gray.count)
                }
            }
        }
        coreLock.unlock()
        DispatchQueue.main.async {
            self.statusText = "CAM LOADED"
        }
    }

    func lastPrintData() -> Data? {
        return lastPrintPng
    }

    func copyLatestFrame(into out: inout [UInt8], lastGen: inout UInt64) -> (Int, Int, Bool) {
        frameLock.lock()
        defer { frameLock.unlock() }
        if frameGeneration == lastGen {
            return (frameW, frameH, false)
        }
        let needed = frameW * frameH * 4
        if out.count < needed {
            out = [UInt8](repeating: 0, count: needed)
        }
        out.replaceSubrange(0..<needed, with: framePixels[0..<needed])
        lastGen = frameGeneration
        return (frameW, frameH, true)
    }

    private func handlePrintJobs(_ raw: Data) {
        guard raw.count >= 4 else { return }
        raw.withUnsafeBytes { ptr in
            var offset = 0
            let count = Int(ptr.loadUnaligned(fromByteOffset: offset, as: UInt32.self))
            offset += 4
            for _ in 0..<count {
                guard offset + 12 <= raw.count else { break }
                let w = Int(ptr.loadUnaligned(fromByteOffset: offset, as: UInt32.self))
                let h = Int(ptr.loadUnaligned(fromByteOffset: offset + 4, as: UInt32.self))
                let byteLen = Int(ptr.loadUnaligned(fromByteOffset: offset + 8, as: UInt32.self))
                offset += 12
                guard w > 0, h > 0, offset + byteLen <= raw.count else { break }
                let rgba = raw.subdata(in: offset..<(offset + byteLen))
                offset += byteLen
                if let provider = CGDataProvider(data: rgba as CFData),
                   let cg = CGImage(
                       width: w,
                       height: h,
                       bitsPerComponent: 8,
                       bitsPerPixel: 32,
                       bytesPerRow: w * 4,
                       space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                       provider: provider,
                       decode: nil,
                       shouldInterpolate: false,
                       intent: .defaultIntent
                   ),
                   let png = UIImage(cgImage: cg).pngData() {
                    self.lastPrintPng = png
                    DispatchQueue.main.async {
                        self.printCount += 1
                        self.statusText = "PRINT #\(self.printCount)"
                    }
                }
            }
        }
    }

    private func start(sampleRate: Double) {
        startAudio(sampleRate: sampleRate)
        if motionManager.isAccelerometerAvailable {
            motionManager.accelerometerUpdateInterval = 1.0 / 60.0
            motionManager.startAccelerometerUpdates(to: .main) { [weak self] data, _ in
                guard let self = self, let accel = data?.acceleration else { return }
                self.coreLock.lock()
                if let h = self.handle {
                    accugb_set_accelerometer(h, Float(accel.x), Float(accel.y))
                }
                self.coreLock.unlock()
            }
        }
        running = true
        let thread = Thread { [weak self] in
            guard let self = self else { return }
            var audioScratch = [Float](repeating: 0, count: 8192)
            let frameInterval = 1.0 / 59.727500569606
            var nextTick = CACurrentMediaTime()
            var lastSramFlush = CACurrentMediaTime()

            while self.running {
                if self.isPaused {
                    Thread.sleep(forTimeInterval: 0.016)
                    nextTick = CACurrentMediaTime()
                    continue
                }

                var w = 0
                var h = 0
                var audioCount = 0
                var rumble = false
                var printData: Data?

                self.coreLock.lock()
                if let ptr = self.handle {
                    accugb_run_frame(ptr)
                    w = Int(accugb_frame_width(ptr))
                    h = Int(accugb_frame_height(ptr))
                    let len = Int(accugb_frame_buffer_len(ptr))
                    if let fb = accugb_frame_buffer_ptr(ptr), len > 0 {
                        self.frameLock.lock()
                        if self.framePixels.count < len {
                            self.framePixels = [UInt8](repeating: 0, count: len)
                        }
                        self.framePixels.withUnsafeMutableBytes { dst in
                            dst.baseAddress?.copyMemory(from: fb, byteCount: len)
                        }
                        self.frameW = w
                        self.frameH = h
                        self.frameGeneration &+= 1
                        self.frameLock.unlock()
                    }
                    audioCount = audioScratch.withUnsafeMutableBufferPointer { buf in
                        guard let base = buf.baseAddress else { return 0 }
                        return Int(accugb_drain_audio(ptr, base, buf.count))
                    }
                    rumble = accugb_rumble_on(ptr)
                    var pLen: Int = 0
                    if let pPtr = accugb_take_print_jobs(ptr, &pLen), pLen > 0 {
                        printData = Data(bytes: pPtr, count: pLen)
                        accugb_buffer_free(pPtr, pLen)
                    }
                }
                self.coreLock.unlock()

                if rumble && !self.lastRumble {
                    DispatchQueue.main.async {
                        self.rumbleFeedback.impactOccurred()
                    }
                }
                self.lastRumble = rumble

                if let pd = printData {
                    self.handlePrintJobs(pd)
                }

                if audioCount > 0 {
                    self.pushAudio(audioScratch, count: audioCount)
                }

                let now = CACurrentMediaTime()
                if now - lastSramFlush >= 1.0 {
                    lastSramFlush = now
                    self.flushSram()
                }

                nextTick += frameInterval
                let sleepSec = nextTick - CACurrentMediaTime()
                if sleepSec > 0.001 {
                    Thread.sleep(forTimeInterval: sleepSec)
                } else if sleepSec < -frameInterval * 4 {
                    nextTick = CACurrentMediaTime()
                }
            }
        }
        thread.name = "accugb-emu"
        thread.qualityOfService = .userInteractive
        emuThread = thread
        thread.start()
    }

    private func stop() {
        running = false
        motionManager.stopAccelerometerUpdates()
        emuThread = nil
        audioEngine?.stop()
        audioEngine = nil
        sourceNode = nil
    }

    private func startAudio(sampleRate: Double) {
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .default, options: [.mixWithOthers])
        try? session.setActive(true)

        let engine = AVAudioEngine()
        guard let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 2) else {
            return
        }
        let node = AVAudioSourceNode { [weak self] _, _, frameCount, audioBufferList -> OSStatus in
            guard let self = self else { return noErr }
            let abl = UnsafeMutableAudioBufferListPointer(audioBufferList)
            let count = Int(frameCount)
            self.audioLock.lock()
            for i in 0..<count {
                var l: Float = 0
                var r: Float = 0
                if self.audioCount >= 2 {
                    l = self.audioRing[self.audioRead]
                    r = self.audioRing[self.audioRead + 1]
                    self.audioRead = (self.audioRead + 2) % self.audioCapacity
                    self.audioCount -= 2
                }
                if abl.count >= 2 {
                    abl[0].mData?.assumingMemoryBound(to: Float.self)[i] = l
                    abl[1].mData?.assumingMemoryBound(to: Float.self)[i] = r
                }
            }
            self.audioLock.unlock()
            return noErr
        }
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        try? engine.start()
        audioEngine = engine
        sourceNode = node
    }

    private func pushAudio(_ samples: [Float], count: Int) {
        let n = count & ~1
        if n == 0 { return }
        audioLock.lock()
        let overflow = audioCount + n - audioCapacity
        if overflow > 0 {
            let drop = overflow & ~1
            audioRead = (audioRead + drop) % audioCapacity
            audioCount = max(0, audioCount - drop)
        }
        for i in stride(from: 0, to: n, by: 2) {
            audioRing[audioWrite] = samples[i]
            audioRing[audioWrite + 1] = samples[i + 1]
            audioWrite = (audioWrite + 2) % audioCapacity
        }
        audioCount += n
        audioLock.unlock()
    }

    private func clearAudio() {
        audioLock.lock()
        audioRead = 0
        audioWrite = 0
        audioCount = 0
        audioLock.unlock()
    }

    private func flushSram() {
        guard !romHash.isEmpty else { return }
        coreLock.lock()
        guard let h = handle, accugb_sram_dirty(h) else {
            coreLock.unlock()
            return
        }
        var len: Int = 0
        guard let ptr = accugb_save_sram(h, &len), len > 0 else {
            accugb_clear_sram_dirty(h)
            coreLock.unlock()
            return
        }
        let data = Data(bytes: ptr, count: len)
        accugb_buffer_free(ptr, len)
        accugb_clear_sram_dirty(h)
        coreLock.unlock()

        try? data.write(to: docsUrl(for: "\(romHash).sav"))
    }

    private func docsUrl(for name: String) -> URL {
        let base = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent(name)
    }

    private func sha256Short(_ data: Data) -> String {
        let digest = SHA256.hash(data: data)
        return digest.prefix(16).map { String(format: "%02x", $0) }.joined()
    }

    private func setupControllerObservers() {
        NotificationCenter.default.addObserver(
            forName: .GCControllerDidConnect,
            object: nil,
            queue: .main
        ) { [weak self] note in
            guard let self = self, let controller = note.object as? GCController else { return }
            self.bindController(controller)
        }
        for controller in GCController.controllers() {
            bindController(controller)
        }
    }

    private func bindController(_ controller: GCController) {
        guard let pad = controller.extendedGamepad else { return }
        pad.dpad.right.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(0, pressed: p) }
        pad.dpad.left.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(1, pressed: p) }
        pad.dpad.up.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(2, pressed: p) }
        pad.dpad.down.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(3, pressed: p) }
        pad.buttonA.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(4, pressed: p) }
        pad.buttonB.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(5, pressed: p) }
        pad.buttonOptions?.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(6, pressed: p) }
        pad.buttonMenu.pressedChangedHandler = { [weak self] _, _, p in self?.setButton(7, pressed: p) }
    }

    private func setupAudioSessionObservers() {
        NotificationCenter.default.addObserver(
            forName: AVAudioSession.interruptionNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.pauseForBackground()
        }
    }
}

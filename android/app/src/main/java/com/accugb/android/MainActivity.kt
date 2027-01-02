package com.accugb.android

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Typeface
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.Gravity
import android.view.KeyEvent
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean

class MainActivity : AppCompatActivity(), SensorEventListener {
    private lateinit var rootLayout: LinearLayout
    private lateinit var topBar: LinearLayout
    private lateinit var statusBar: LinearLayout
    private lateinit var stageLayout: FrameLayout
    private lateinit var gameView: GameSurfaceView
    private lateinit var titleText: TextView
    private lateinit var statusText: TextView
    private lateinit var pauseBtn: Button
    private lateinit var gbFont: Typeface
    private val barButtons = mutableListOf<Button>()

    private var sensorManager: SensorManager? = null
    private var accelerometer: Sensor? = null
    private var vibrator: Vibrator? = null
    private var lastRumble = false

    private val prefs by lazy { getSharedPreferences("accugb_prefs", MODE_PRIVATE) }
    private var themeIndex = 0
    private var hardwareMode = 0
    private var bootMode = 1
    private var shaderPreset = 0
    private var integerScale = true
    private var sgbBorder = false
    private var gbPalette = 0
    private var gbcColor = 3
    private var frameBlend = 0
    private var highpassMode = 0
    private var workboyEnabled = false

    private val coreLock = Any()
    private var core: AccuGbCore? = null
    private var currentRomBytes: ByteArray? = null
    private var currentRomName = ""
    private var romHash = ""
    private var lastPrintPng: ByteArray? = null
    private var printCount = 0
    private var pendingExportBytes: ByteArray? = null
    private var running = AtomicBoolean(false)
    private var paused = AtomicBoolean(false)
    private var emuThread: Thread? = null
    private var audioTrack: AudioTrack? = null

    private val hardwareLabels = arrayOf(
        "Auto", "DMG", "DMG-0", "MGB", "SGB", "SGB2",
        "CGB", "CGB-0", "CGB-E", "AGB", "AGB-0"
    )
    private val shaderLabels = arrayOf("Off", "Dot-Matrix", "GBC Subpx", "CRT")
    private val gbcColorLabels = arrayOf("Raw", "BGB 1.5", "BGB 1.6", "GBC")
    private val highpassLabels = arrayOf("Accurate", "Preserve", "Off")

    private val openRomLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uri: Uri = result.data?.data ?: return@registerForActivityResult
        loadRomFromUri(uri)
    }

    private val importSavLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uri: Uri = result.data?.data ?: return@registerForActivityResult
        val bytes = readUriBytes(uri) ?: return@registerForActivityResult
        synchronized(coreLock) {
            core?.loadSram(bytes)
        }
        if (romHash.isNotEmpty()) {
            try { File(filesDir, "$romHash.sav").writeBytes(bytes) } catch (_: Exception) {}
        }
        statusText.text = "IMPORTED SAV"
    }

    private val importBessLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uri: Uri = result.data?.data ?: return@registerForActivityResult
        val bytes = readUriBytes(uri) ?: return@registerForActivityResult
        val ok = synchronized(coreLock) { core?.importBess(bytes) == true }
        statusText.text = if (ok) "IMPORTED BESS" else "INVALID BESS"
    }

    private val importCamLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uri: Uri = result.data?.data ?: return@registerForActivityResult
        loadCameraImageFromUri(uri)
    }

    private val exportFileLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uri: Uri = result.data?.data ?: return@registerForActivityResult
        val payload = pendingExportBytes ?: return@registerForActivityResult
        pendingExportBytes = null
        try {
            contentResolver.openOutputStream(uri)?.use { it.write(payload) }
            statusText.text = "EXPORTED"
        } catch (_: Exception) {
            statusText.text = "EXPORT FAIL"
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        loadPrefs()

        gbFont = try {
            Typeface.createFromAsset(assets, "fonts/Early Gameboy.ttf")
        } catch (_: Exception) {
            Typeface.MONOSPACE
        }

        rootLayout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }

        topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(12, 10, 12, 10)
        }

        val openBtn = makeBarButton("OPEN") {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
            }
            openRomLauncher.launch(intent)
        }
        pauseBtn = makeBarButton("PAUSE") {
            val next = !paused.get()
            paused.set(next)
            pauseBtn.text = if (next) "PLAY" else "PAUSE"
            if (next) {
                flushSram()
                statusText.text = "PAUSED"
            } else {
                statusText.text = "RUNNING"
            }
        }
        val resetBtn = makeBarButton("RST") {
            synchronized(coreLock) {
                core?.reset()
                core?.let { applySettingsToCore(it) }
            }
        }
        val savesBtn = makeBarButton("SAV") {
            showSavesDialog()
        }
        val optsBtn = makeBarButton("OPT") {
            showSettingsDialog()
        }

        topBar.addView(openBtn)
        topBar.addView(pauseBtn)
        topBar.addView(resetBtn)
        topBar.addView(savesBtn)
        topBar.addView(optsBtn)

        stageLayout = FrameLayout(this)

        gameView = GameSurfaceView(this).apply {
            setShaderPreset(shaderPreset)
            setIntegerScale(integerScale)
        }
        val touchView = TouchControlsView(this) { btn, pressed ->
            synchronized(coreLock) {
                core?.setButton(btn, pressed)
            }
        }
        stageLayout.addView(
            gameView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        stageLayout.addView(
            touchView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )

        statusBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(16, 8, 16, 8)
        }
        titleText = TextView(this).apply {
            text = "AccuGB 1.0.4"
            typeface = gbFont
            textSize = 9f
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        statusText = TextView(this).apply {
            text = "READY"
            typeface = gbFont
            textSize = 9f
        }
        statusBar.addView(titleText)
        statusBar.addView(statusText)

        rootLayout.addView(
            topBar,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )
        rootLayout.addView(
            stageLayout,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        )
        rootLayout.addView(
            statusBar,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        setContentView(rootLayout)
        applyTheme()

        sensorManager = getSystemService(SENSOR_SERVICE) as? SensorManager
        accelerometer = sensorManager?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)
        vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            (getSystemService(VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            getSystemService(VIBRATOR_SERVICE) as? Vibrator
        }
    }

    private fun loadPrefs() {
        themeIndex = prefs.getInt("themeIndex", 0)
        hardwareMode = prefs.getInt("hardwareMode", 0)
        bootMode = prefs.getInt("bootMode", 1)
        shaderPreset = prefs.getInt("shaderPreset", 0)
        integerScale = prefs.getBoolean("integerScale", true)
        sgbBorder = prefs.getBoolean("sgbBorder", false)
        gbPalette = prefs.getInt("gbPalette", 0)
        gbcColor = prefs.getInt("gbcColor", 3)
        frameBlend = prefs.getInt("frameBlend", 0)
        highpassMode = prefs.getInt("highpassMode", 0)
        workboyEnabled = prefs.getBoolean("workboyEnabled", false)
    }

    private fun savePrefs() {
        prefs.edit()
            .putInt("themeIndex", themeIndex)
            .putInt("hardwareMode", hardwareMode)
            .putInt("bootMode", bootMode)
            .putInt("shaderPreset", shaderPreset)
            .putBoolean("integerScale", integerScale)
            .putBoolean("sgbBorder", sgbBorder)
            .putInt("gbPalette", gbPalette)
            .putInt("gbcColor", gbcColor)
            .putInt("frameBlend", frameBlend)
            .putInt("highpassMode", highpassMode)
            .putBoolean("workboyEnabled", workboyEnabled)
            .apply()
    }

    private fun applyTheme() {
        val t = AccuThemes.get(themeIndex)
        rootLayout.setBackgroundColor(t.bg)
        stageLayout.setBackgroundColor(t.bg)
        topBar.setBackgroundColor(t.chrome)
        statusBar.setBackgroundColor(t.chrome)
        titleText.setTextColor(t.muted)
        statusText.setTextColor(t.muted)
        for (btn in barButtons) {
            btn.setTextColor(t.text)
        }
        window.statusBarColor = t.chrome
        window.navigationBarColor = t.bg
    }

    private fun applySettingsToCore(c: AccuGbCore) {
        c.setGbPalette(gbPalette)
        c.setGbcColorCorrection(gbcColor)
        c.setFrameBlend(frameBlend)
        c.setHighpassMode(highpassMode)
        c.setSgbBorder(sgbBorder)
        c.setWorkboyEnabled(workboyEnabled)
    }

    private fun makeBarButton(label: String, onClick: () -> Unit): Button {
        return Button(this).apply {
            text = label
            typeface = gbFont
            textSize = 9f
            setBackgroundColor(Color.TRANSPARENT)
            minWidth = 0
            minimumWidth = 0
            setPadding(16, 10, 16, 10)
            setOnClickListener { onClick() }
            barButtons.add(this)
        }
    }

    private fun showSavesDialog() {
        val items = arrayOf(
            "Save Slot 1", "Load Slot 1",
            "Save Slot 2", "Load Slot 2",
            "Save Slot 3", "Load Slot 3",
            "Save Slot 4", "Load Slot 4",
            "Export .sav", "Import .sav",
            "Export BESS", "Import BESS"
        )
        AlertDialog.Builder(this)
            .setTitle("Saves & States")
            .setItems(items) { _, which ->
                when (which) {
                    0 -> saveStateSlot(1)
                    1 -> loadStateSlot(1)
                    2 -> saveStateSlot(2)
                    3 -> loadStateSlot(2)
                    4 -> saveStateSlot(3)
                    5 -> loadStateSlot(3)
                    6 -> saveStateSlot(4)
                    7 -> loadStateSlot(4)
                    8 -> exportBytes(
                        "${currentRomName.ifBlank { "accugb" }}.sav",
                        synchronized(coreLock) { core?.saveSram() } ?: ByteArray(0)
                    )
                    9 -> launchOpenDocument(importSavLauncher)
                    10 -> exportBytes(
                        "${currentRomName.ifBlank { "accugb" }}.bess",
                        synchronized(coreLock) { core?.exportBess() } ?: ByteArray(0)
                    )
                    11 -> launchOpenDocument(importBessLauncher)
                }
            }
            .show()
    }

    private fun showSettingsDialog() {
        val items = arrayOf(
            "Theme: ${AccuThemes.get(themeIndex).label}",
            "Model: ${hardwareLabels[hardwareMode]}",
            "Boot: ${if (bootMode == 1) "Boot ROM" else "Skip Boot"}",
            "Shader: ${shaderLabels[shaderPreset]}",
            "Scale: ${if (integerScale) "Integer" else "Fit"}",
            "SGB Border: ${if (sgbBorder) "On" else "Off"}",
            "DMG Palette: $gbPalette",
            "GBC Color: ${gbcColorLabels[gbcColor]}",
            "Frame Blend: $frameBlend",
            "High-Pass: ${highpassLabels[highpassMode]}",
            "WorkBoy: ${if (workboyEnabled) "On" else "Off"}",
            "Pocket Camera Image",
            "Export Last Print ($printCount)"
        )
        AlertDialog.Builder(this)
            .setTitle("Settings")
            .setItems(items) { _, which ->
                when (which) {
                    0 -> showThemePicker()
                    1 -> {
                        hardwareMode = (hardwareMode + 1) % hardwareLabels.size
                        savePrefs()
                        reloadCurrentRom()
                    }
                    2 -> {
                        bootMode = if (bootMode == 1) 0 else 1
                        savePrefs()
                        reloadCurrentRom()
                    }
                    3 -> {
                        shaderPreset = (shaderPreset + 1) % shaderLabels.size
                        savePrefs()
                        gameView.setShaderPreset(shaderPreset)
                    }
                    4 -> {
                        integerScale = !integerScale
                        savePrefs()
                        gameView.setIntegerScale(integerScale)
                    }
                    5 -> {
                        sgbBorder = !sgbBorder
                        savePrefs()
                        redrawCore()
                    }
                    6 -> {
                        gbPalette = (gbPalette + 1) % 13
                        savePrefs()
                        redrawCore()
                    }
                    7 -> {
                        gbcColor = (gbcColor + 1) % gbcColorLabels.size
                        savePrefs()
                        redrawCore()
                    }
                    8 -> {
                        frameBlend = (frameBlend + 1) % 8
                        savePrefs()
                        redrawCore()
                    }
                    9 -> {
                        highpassMode = (highpassMode + 1) % highpassLabels.size
                        savePrefs()
                        synchronized(coreLock) { core?.setHighpassMode(highpassMode) }
                    }
                    10 -> {
                        workboyEnabled = !workboyEnabled
                        savePrefs()
                        synchronized(coreLock) { core?.setWorkboyEnabled(workboyEnabled) }
                    }
                    11 -> {
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "image/*"
                        }
                        importCamLauncher.launch(intent)
                    }
                    12 -> {
                        val png = lastPrintPng
                        if (png != null && png.isNotEmpty()) {
                            exportBytes("${currentRomName.ifBlank { "accugb" }}-print-$printCount.png", png)
                        } else {
                            statusText.text = "NO PRINTS"
                        }
                    }
                }
            }
            .show()
    }

    private fun showThemePicker() {
        AlertDialog.Builder(this)
            .setTitle("Theme")
            .setItems(AccuThemes.labels) { _, idx ->
                themeIndex = idx
                savePrefs()
                applyTheme()
            }
            .show()
    }

    private fun redrawCore() {
        synchronized(coreLock) {
            core?.let {
                applySettingsToCore(it)
                it.redraw()
            }
        }
    }

    private fun reloadCurrentRom() {
        val bytes = currentRomBytes ?: return
        loadRomBytes(bytes, currentRomName)
    }

    private fun launchOpenDocument(launcher: androidx.activity.result.ActivityResultLauncher<Intent>) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        launcher.launch(intent)
    }

    private fun exportBytes(filename: String, data: ByteArray) {
        if (data.isEmpty()) {
            statusText.text = "EMPTY"
            return
        }
        pendingExportBytes = data
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/octet-stream"
            putExtra(Intent.EXTRA_TITLE, filename)
        }
        exportFileLauncher.launch(intent)
    }

    private fun readUriBytes(uri: Uri): ByteArray? = try {
        contentResolver.openInputStream(uri)?.use { it.readBytes() }
    } catch (_: Exception) {
        null
    }

    private fun loadCameraImageFromUri(uri: Uri) {
        val bytes = readUriBytes(uri) ?: return
        val decoded = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return
        val scaled = Bitmap.createScaledBitmap(decoded, 128, 120, true)
        val gray = ByteArray(128 * 120)
        for (y in 0 until 120) {
            for (x in 0 until 128) {
                val px = scaled.getPixel(x, y)
                val luma = (Color.red(px) * 0.299 + Color.green(px) * 0.587 + Color.blue(px) * 0.114).toInt().coerceIn(0, 255)
                gray[y * 128 + x] = luma.toByte()
            }
        }
        synchronized(coreLock) {
            core?.setCameraFrame(gray)
        }
        statusText.text = "CAM LOADED"
    }

    private fun handlePrintJobs(raw: ByteArray) {
        if (raw.size < 4) return
        val bb = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN)
        val count = bb.int
        for (i in 0 until count) {
            if (bb.remaining() < 12) break
            val w = bb.int
            val h = bb.int
            val byteLen = bb.int
            if (byteLen <= 0 || bb.remaining() < byteLen || w <= 0 || h <= 0) break
            val rgba = ByteArray(byteLen)
            bb.get(rgba)
            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            bmp.copyPixelsFromBuffer(ByteBuffer.wrap(rgba))
            val out = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            lastPrintPng = out.toByteArray()
            printCount++
            runOnUiThread {
                statusText.text = "PRINT #$printCount"
            }
        }
    }

    override fun onSensorChanged(event: SensorEvent) {
        if (event.sensor.type == Sensor.TYPE_ACCELEROMETER) {
            val xG = event.values[0] / SensorManager.GRAVITY_EARTH
            val yG = event.values[1] / SensorManager.GRAVITY_EARTH
            synchronized(coreLock) {
                core?.setAccelerometer(xG, yG)
            }
        }
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}

    private fun loadRomFromUri(uri: Uri) {
        val bytes = readUriBytes(uri) ?: return
        loadRomBytes(bytes, "")
    }

    private fun loadRomBytes(bytes: ByteArray, fallbackName: String) {
        stopLoop()
        flushSram()

        val hash = sha256Short(bytes)
        val created = AccuGbCore.create(bytes, hardwareMode, bootMode) ?: return
        val sampleRate = 48000
        created.setSampleRate(sampleRate)
        applySettingsToCore(created)

        val savFile = File(filesDir, "$hash.sav")
        if (savFile.exists()) {
            created.loadSram(savFile.readBytes())
        }

        synchronized(coreLock) {
            core?.close()
            core = created
            currentRomBytes = bytes
            romHash = hash
        }

        val name = created.title().ifBlank { fallbackName.ifBlank { "UNTITLED" } }
        currentRomName = name
        titleText.text = "AccuGB 1.0.4: $name"
        statusText.text = "RUNNING"
        paused.set(false)
        pauseBtn.text = "PAUSE"
        startLoop(sampleRate)
    }

    private fun startLoop(sampleRate: Int) {
        if (running.get()) return
        val minBuf = AudioTrack.getMinBufferSize(
            sampleRate,
            AudioFormat.CHANNEL_OUT_STEREO,
            AudioFormat.ENCODING_PCM_FLOAT
        ).coerceAtLeast(4096)

        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(sampleRate)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                    .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                    .build()
            )
            .setBufferSizeInBytes(minBuf * 2)
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
        track.play()
        audioTrack = track
        running.set(true)

        val frameBuf = ByteBuffer.allocateDirect(256 * 224 * 4)
        val audioBuf = FloatArray(8192)
        val frameNs = 16_742_706L

        emuThread = Thread {
            var nextTick = System.nanoTime()
            var lastSramFlush = System.currentTimeMillis()
            while (running.get()) {
                if (paused.get()) {
                    Thread.sleep(16)
                    nextTick = System.nanoTime()
                    continue
                }
                val w: Int
                val h: Int
                val audioCount: Int
                val rumble: Boolean
                val printRaw: ByteArray
                synchronized(coreLock) {
                    val c = core
                    if (c == null) {
                        w = 0
                        h = 0
                        audioCount = 0
                        rumble = false
                        printRaw = ByteArray(0)
                    } else {
                        c.runFrame()
                        w = c.frameWidth()
                        h = c.frameHeight()
                        c.copyFramebuffer(frameBuf)
                        audioCount = c.drainAudio(audioBuf)
                        rumble = c.rumbleOn()
                        printRaw = c.takePrintJobs()
                    }
                }
                if (rumble && !lastRumble) {
                    vibrator?.vibrate(VibrationEffect.createOneShot(45L, VibrationEffect.DEFAULT_AMPLITUDE))
                }
                lastRumble = rumble
                if (printRaw.isNotEmpty()) {
                    handlePrintJobs(printRaw)
                }
                if (w > 0 && h > 0) {
                    gameView.submitFrame(frameBuf, w, h)
                }
                if (audioCount > 0) {
                    track.write(audioBuf, 0, audioCount, AudioTrack.WRITE_NON_BLOCKING)
                }
                val nowMs = System.currentTimeMillis()
                if (nowMs - lastSramFlush >= 1000L) {
                    lastSramFlush = nowMs
                    flushSram()
                }
                nextTick += frameNs
                val sleepNs = nextTick - System.nanoTime()
                if (sleepNs > 1_000_000L) {
                    Thread.sleep(sleepNs / 1_000_000L, (sleepNs % 1_000_000L).toInt())
                } else if (sleepNs < -frameNs * 4) {
                    nextTick = System.nanoTime()
                }
            }
        }.apply {
            name = "accugb-emu"
            start()
        }
    }

    private fun stopLoop() {
        running.set(false)
        emuThread?.join(500)
        emuThread = null
        audioTrack?.let {
            try {
                it.stop()
                it.release()
            } catch (_: Exception) {}
        }
        audioTrack = null
    }

    private fun flushSram() {
        val hash = romHash
        if (hash.isEmpty()) return
        val data = synchronized(coreLock) {
            val c = core ?: return
            if (!c.sramDirty()) return
            val bytes = c.saveSram()
            c.clearSramDirty()
            bytes
        }
        if (data.isNotEmpty()) {
            try {
                File(filesDir, "$hash.sav").writeBytes(data)
            } catch (_: Exception) {}
        }
    }

    private fun saveStateSlot(slot: Int) {
        val hash = romHash
        if (hash.isEmpty()) return
        val bytes = synchronized(coreLock) { core?.saveState() } ?: return
        if (bytes.isEmpty()) return
        try {
            File(filesDir, "$hash.slot$slot").writeBytes(bytes)
            statusText.text = "SAVED $slot"
        } catch (_: Exception) {}
    }

    private fun loadStateSlot(slot: Int) {
        val hash = romHash
        if (hash.isEmpty()) return
        val file = File(filesDir, "$hash.slot$slot")
        if (!file.exists()) {
            statusText.text = "SLOT $slot EMPTY"
            return
        }
        val ok = synchronized(coreLock) { core?.loadState(file.readBytes()) == true }
        statusText.text = if (ok) "LOADED $slot" else "SLOT $slot BAD"
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        val btn = mapKeyCode(keyCode) ?: return super.onKeyDown(keyCode, event)
        synchronized(coreLock) { core?.setButton(btn, true) }
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent?): Boolean {
        val btn = mapKeyCode(keyCode) ?: return super.onKeyUp(keyCode, event)
        synchronized(coreLock) { core?.setButton(btn, false) }
        return true
    }

    private fun mapKeyCode(keyCode: Int): Int? = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_RIGHT -> 0
        KeyEvent.KEYCODE_DPAD_LEFT -> 1
        KeyEvent.KEYCODE_DPAD_UP -> 2
        KeyEvent.KEYCODE_DPAD_DOWN -> 3
        KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_X -> 4
        KeyEvent.KEYCODE_BUTTON_B, KeyEvent.KEYCODE_Z -> 5
        KeyEvent.KEYCODE_BUTTON_SELECT, KeyEvent.KEYCODE_SHIFT_RIGHT -> 6
        KeyEvent.KEYCODE_BUTTON_START, KeyEvent.KEYCODE_ENTER -> 7
        else -> null
    }

    private fun sha256Short(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        val sb = StringBuilder(32)
        for (i in 0 until 16) {
            sb.append(String.format("%02x", digest[i]))
        }
        return sb.toString()
    }

    override fun onPause() {
        super.onPause()
        sensorManager?.unregisterListener(this)
        paused.set(true)
        flushSram()
        gameView.onPause()
    }

    override fun onResume() {
        super.onResume()
        accelerometer?.let {
            sensorManager?.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME)
        }
        gameView.onResume()
    }

    override fun onDestroy() {
        stopLoop()
        flushSram()
        synchronized(coreLock) {
            core?.close()
            core = null
        }
        super.onDestroy()
    }
}

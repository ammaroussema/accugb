import init, { Emulator } from "./pkg/accugb.js";
import {
    hashRom,
    loadSram,
    saveSram,
    loadStateSlot,
    saveStateSlot,
    triggerDownload,
} from "./storage.js";
import { WebGlShaderRenderer } from "./gl-renderer.js";
import { WavRecorder } from "./wav.js";

const APP_VERSION = "1.0.4";
const GB_FPS = 59.727500569606;
const FRAME_MS = 1000 / GB_FPS;
const MAX_FRAME_ACCUM_MS = FRAME_MS * 4;
const SPEED_STEPS = [1, 2, 4, 0.5];
const SETTINGS_KEY = "accugb-web-settings";

const KEY_MAP = {
    ArrowRight: 0,
    KeyD: 0,
    ArrowLeft: 1,
    KeyA: 1,
    ArrowUp: 2,
    KeyW: 2,
    ArrowDown: 3,
    KeyS: 3,
    KeyX: 4,
    KeyJ: 4,
    KeyZ: 5,
    KeyK: 5,
    ShiftLeft: 6,
    ShiftRight: 6,
    Backspace: 6,
    Enter: 7,
};

const SLOT_KEYS = {
    Digit1: 1,
    Digit2: 2,
    Digit3: 3,
    Digit4: 4,
};

const GAMEPAD_MAP = [
    [15, 0],
    [14, 1],
    [12, 2],
    [13, 3],
    [0, 4],
    [1, 5],
    [8, 6],
    [9, 7],
];

const screen = document.getElementById("screen");
const screenGl = document.getElementById("screen-gl");
const stage = document.getElementById("stage");
const emptyState = document.getElementById("empty-state");
const dropOverlay = document.getElementById("drop-overlay");
const savesPanel = document.getElementById("saves-panel");
const toolsPanel = document.getElementById("tools-panel");
const settingsPanel = document.getElementById("settings-panel");
const keysPanel = document.getElementById("keys-panel");
const romInput = document.getElementById("rom-input");
const romTitleEl = document.getElementById("rom-title");
const statusEl = document.getElementById("status");
const btnPause = document.getElementById("btn-pause");
const btnStep = document.getElementById("btn-step");
const btnReset = document.getElementById("btn-reset");
const btnSpeed = document.getElementById("btn-speed");
const btnScale = document.getElementById("btn-scale");
const btnMute = document.getElementById("btn-mute");
const btnFullscreen = document.getElementById("btn-fullscreen");
const btnSaves = document.getElementById("btn-saves");
const btnTools = document.getElementById("btn-tools");
const btnSettings = document.getElementById("btn-settings");
const btnKeys = document.getElementById("btn-keys");
const btnWav = document.getElementById("btn-wav");
const optWorkboy = document.getElementById("opt-workboy");
const btnCamToggle = document.getElementById("btn-cam-toggle");
const lblCamImg = document.getElementById("lbl-cam-img");
const inputCamImg = document.getElementById("input-cam-img");
const camVideo = document.getElementById("cam-video");
const printerGallery = document.getElementById("printer-gallery");
const btnExportSav = document.getElementById("btn-export-sav");
const lblImportSav = document.getElementById("lbl-import-sav");
const inputImportSav = document.getElementById("input-import-sav");
const btnExportBess = document.getElementById("btn-export-bess");
const lblImportBess = document.getElementById("lbl-import-bess");
const inputImportBess = document.getElementById("input-import-bess");
const optTheme = document.getElementById("opt-theme");
const optHardware = document.getElementById("opt-hardware");
const optBoot = document.getElementById("opt-boot");
const optGbPal = document.getElementById("opt-gb-pal");
const optGbcColor = document.getElementById("opt-gbc-color");
const optShader = document.getElementById("opt-shader");
const optBlend = document.getElementById("opt-blend");
const optHighpass = document.getElementById("opt-highpass");
const optSgbBorder = document.getElementById("opt-sgb-border");

const ctx = screen.getContext("2d", { alpha: false });
ctx.imageSmoothingEnabled = false;
const glRenderer = new WebGlShaderRenderer(screenGl);

const camCanvas = document.createElement("canvas");
camCanvas.width = 128;
camCanvas.height = 120;
const camCtx = camCanvas.getContext("2d", { willReadFrequently: true });

const srcCanvas = document.createElement("canvas");
srcCanvas.width = 160;
srcCanvas.height = 144;
const srcCtx = srcCanvas.getContext("2d", { alpha: false });
srcCtx.imageSmoothingEnabled = false;

const THEMES = {
    dark: null,
    light: { light: true },
    "gb-off-white": { dark: false, shell: [214, 210, 196] },
    "gb-white": { dark: false, shell: [255, 255, 255], intensity: 1.6 },
    "gb-red": { dark: true, shell: [168, 50, 50] },
    "gb-black": { dark: true, shell: [10, 10, 10], intensity: 1.6 },
    "gb-green": { dark: true, shell: [39, 128, 74] },
    "gb-yellow": { dark: false, shell: [242, 194, 48] },
    "gb-blue": { dark: true, shell: [43, 76, 155] },
    "gb-hot-pink": { dark: true, shell: [214, 51, 108] },
    "gb-pink": { dark: false, shell: [242, 167, 195] },
    "mgb-silver": { dark: false, shell: [192, 196, 204] },
    "mgb-purple": { dark: true, shell: [108, 74, 176] },
    "mgb-ice-blue": { dark: false, shell: [168, 204, 232] },
    "mgb-emerald": { dark: true, shell: [14, 122, 95] },
    "mgb-gold": { dark: false, shell: [207, 165, 58] },
    "mgb-light-green": { dark: false, shell: [168, 216, 168] },
    "gbc-atomic-purple": { dark: true, shell: [124, 107, 217] },
    "gbc-berry": { dark: true, shell: [184, 31, 77] },
    "gbc-dandelion": { dark: false, shell: [255, 201, 7] },
    "gbc-grape": { dark: true, shell: [134, 46, 156] },
    "gbc-teal": { dark: true, shell: [23, 133, 130] },
    "gbc-kiwi": { dark: false, shell: [168, 194, 86] },
    "gbc-orange": { dark: true, shell: [217, 123, 34] },
};

function mixRgb(a, b, t) {
    return [
        Math.round(a[0] + (b[0] - a[0]) * t),
        Math.round(a[1] + (b[1] - a[1]) * t),
        Math.round(a[2] + (b[2] - a[2]) * t),
    ];
}

function rgbCss(c) {
    return `rgb(${c[0]}, ${c[1]}, ${c[2]})`;
}

function applyTheme(slug) {
    const root = document.documentElement.style;
    const def = THEMES[slug];
    if (!def) {
        root.colorScheme = "dark";
        root.setProperty("--bg", "#141414");
        root.setProperty("--chrome", "#1f1f1f");
        root.setProperty("--panel-bg", "#1f1f1f");
        root.setProperty("--ctrl-bg", "#262626");
        root.setProperty("--input-bg", "#141414");
        root.setProperty("--chrome-hover", "#2c2c2c");
        root.setProperty("--chrome-active", "#383838");
        root.setProperty("--border", "#2e2e2e");
        root.setProperty("--text", "#f5f5f5");
        root.setProperty("--muted", "#8a8a8a");
        return;
    }
    if (def.light) {
        root.colorScheme = "light";
        root.setProperty("--bg", "#e8e8e8");
        root.setProperty("--chrome", "#f4f4f4");
        root.setProperty("--panel-bg", "#f8f8f8");
        root.setProperty("--ctrl-bg", "#ebebeb");
        root.setProperty("--input-bg", "#ffffff");
        root.setProperty("--chrome-hover", "#e0e0e0");
        root.setProperty("--chrome-active", "#d2d2d2");
        root.setProperty("--border", "#c8c8c8");
        root.setProperty("--text", "#141414");
        root.setProperty("--muted", "#5e5e5e");
        return;
    }
    const baseDark = def.dark;
    const shell = def.shell;
    const intensity = def.intensity || 1.0;
    const towards = baseDark ? [255, 255, 255] : [0, 0, 0];
    const extreme = baseDark ? [0, 0, 0] : [255, 255, 255];
    const ink = baseDark ? [245, 245, 245] : [20, 20, 20];
    const panelFill = mixRgb(shell, [255, 255, 255], Math.min((baseDark ? 0.10 : 0.30) * intensity, 0.7));
    const inputFill = mixRgb(shell, extreme, baseDark ? 0.35 : 0.55);
    const ctrlFill = mixRgb(shell, towards, Math.min(0.10 * intensity, 0.85));
    const hoverFill = mixRgb(shell, towards, Math.min(0.18 * intensity, 0.85));
    const activeFill = mixRgb(shell, towards, Math.min(0.24 * intensity, 0.85));
    const borderFill = mixRgb(shell, towards, Math.min(0.22 * intensity, 0.7));
    const mutedFill = mixRgb(ink, shell, 0.35);

    root.colorScheme = baseDark ? "dark" : "light";
    root.setProperty("--bg", rgbCss(mixRgb(shell, extreme, baseDark ? 0.35 : 0.12)));
    root.setProperty("--chrome", rgbCss(shell));
    root.setProperty("--panel-bg", rgbCss(panelFill));
    root.setProperty("--ctrl-bg", rgbCss(ctrlFill));
    root.setProperty("--input-bg", rgbCss(inputFill));
    root.setProperty("--chrome-hover", rgbCss(hoverFill));
    root.setProperty("--chrome-active", rgbCss(activeFill));
    root.setProperty("--border", rgbCss(borderFill));
    root.setProperty("--text", rgbCss(ink));
    root.setProperty("--muted", rgbCss(mutedFill));
}

const defaultSettings = {
    theme: "dark",
    hardwareMode: 0,
    bootMode: 1,
    gbPalette: 0,
    gbcColor: 3,
    shaderPreset: 0,
    frameBlend: 0,
    highpass: 0,
    sgbBorder: false,
    integerScale: true,
    muted: false,
};

let settings = loadSettings();
let wasmMemory = null;
let emu = null;
let currentRomId = "";
let currentRomBytes = null;
let currentRomFileName = "";
let currentGameName = "";
let audioCtx = null;
let workletNode = null;
let audioReady = false;
let audioInitPromise = null;
let audioQueuedFrames = 0;
let paused = false;
let speedIdx = 0;
let tabFastForward = false;

let cachedBuffer = null;
let cachedPtr = 0;
let cachedLen = 0;
let srcWidth = 160;
let srcHeight = 144;
let cachedImageData = null;
let currentScaleLabel = "";

let lastTime = 0;
let accumMs = 0;
let fpsFrames = 0;
let fpsLastTime = 0;
let currentFps = 0;
let lastSramCheck = 0;
let noticeText = "";
let noticeUntil = 0;
let dragDepth = 0;
let wavRecorder = null;
let camStream = null;
let lastCamCapture = 0;
let printCount = 0;

const keyButtons = new Set();
const touchButtons = new Set();
const padButtons = new Set();
const combinedButtons = new Array(8).fill(false);

function loadSettings() {
    try {
        const raw = localStorage.getItem(SETTINGS_KEY);
        if (!raw) {
            return { ...defaultSettings };
        }
        return { ...defaultSettings, ...JSON.parse(raw) };
    } catch {
        return { ...defaultSettings };
    }
}

function persistSettings() {
    try {
        localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
    } catch {}
}

function applySettingsToUi() {
    optTheme.value = settings.theme || "dark";
    applyTheme(optTheme.value);
    optHardware.value = String(settings.hardwareMode);
    optBoot.value = String(settings.bootMode);
    optGbPal.value = String(settings.gbPalette);
    optGbcColor.value = String(settings.gbcColor);
    optShader.value = String(settings.shaderPreset);
    optBlend.value = String(settings.frameBlend);
    optHighpass.value = String(settings.highpass);
    optSgbBorder.checked = Boolean(settings.sgbBorder);
}

function applySettingsToEmu(target) {
    if (!target) {
        return;
    }
    target.set_gb_palette(settings.gbPalette);
    target.set_gbc_color_correction(settings.gbcColor);
    target.set_frame_blend(settings.frameBlend);
    target.set_highpass_mode(settings.highpass);
    target.set_sgb_border(settings.sgbBorder);
}

function showNotice(text, ms = 1800) {
    noticeText = text;
    noticeUntil = performance.now() + ms;
    setStatus(text);
}

function displayNameForFile(filename) {
    if (!filename) {
        return "";
    }
    const base = filename.split(/[/\\]/).pop() || filename;
    const paren = base.indexOf("(");
    const dot = base.lastIndexOf(".");
    const end = paren !== -1 ? paren : dot !== -1 ? dot : base.length;
    const truncated = base.slice(0, end).trimEnd();
    return truncated || base;
}

function windowTitle() {
    if (!currentGameName) {
        return `AccuGB ${APP_VERSION}`;
    }
    return `AccuGB ${APP_VERSION}: ${currentGameName}`;
}

function updateTitle() {
    const base = windowTitle();
    romTitleEl.textContent = base;
    if (emu && !paused && currentFps > 0) {
        document.title = `${base} - ${Math.round(currentFps)} fps`;
    } else {
        document.title = base;
    }
}

function setStatus(text) {
    statusEl.textContent = text;
}

function formatStatus() {
    if (performance.now() < noticeUntil && noticeText) {
        return noticeText;
    }
    if (!emu) {
        return "Ready";
    }
    const speed = effectiveSpeed();
    const speedTag = speed !== 1 ? ` · ${speed}x` : "";
    if (paused) {
        return `Paused · ${currentScaleLabel}`;
    }
    return `${currentFps.toFixed(1)} FPS${speedTag} · ${currentScaleLabel}`;
}

function effectiveSpeed() {
    return tabFastForward ? 4 : SPEED_STEPS[speedIdx];
}

function closePanels(except = null) {
    const entries = [
        [savesPanel, btnSaves],
        [toolsPanel, btnTools],
        [settingsPanel, btnSettings],
        [keysPanel, btnKeys],
    ];
    for (const [panel, btn] of entries) {
        if (panel !== except) {
            panel.classList.add("hidden");
            btn.classList.remove("active");
        }
    }
}

function togglePanel(panel, btn) {
    const willOpen = panel.classList.contains("hidden");
    closePanels(willOpen ? panel : null);
    panel.classList.toggle("hidden", !willOpen);
    btn.classList.toggle("active", willOpen);
}

function updateControls() {
    const loaded = emu !== null;
    btnPause.disabled = !loaded;
    btnStep.disabled = !loaded;
    btnReset.disabled = !loaded;
    btnWav.disabled = !loaded;
    btnWav.textContent = wavRecorder ? "Stop WAV" : "Record WAV";
    btnWav.classList.toggle("recording", Boolean(wavRecorder));
    optWorkboy.disabled = !loaded;
    optWorkboy.checked = loaded && emu.workboy_enabled();
    btnCamToggle.disabled = !loaded;
    btnCamToggle.textContent = camStream ? "Stop Cam" : "Webcam";
    btnCamToggle.classList.toggle("active", Boolean(camStream));
    inputCamImg.disabled = !loaded;
    lblCamImg.classList.toggle("disabled", !loaded);
    btnExportSav.disabled = !loaded;
    inputImportSav.disabled = !loaded;
    lblImportSav.classList.toggle("disabled", !loaded);
    btnExportBess.disabled = !loaded;
    inputImportBess.disabled = !loaded;
    lblImportBess.classList.toggle("disabled", !loaded);

    for (const el of document.querySelectorAll("[data-save-slot],[data-load-slot]")) {
        el.disabled = !loaded;
    }

    btnPause.textContent = paused ? "Resume" : "Pause";
    btnPause.classList.toggle("active", paused && loaded);
    btnSpeed.textContent = `${effectiveSpeed()}x`;
    btnSpeed.classList.toggle("active", effectiveSpeed() !== 1);
    btnScale.textContent = settings.integerScale ? "Integer" : "Fit";
    btnScale.classList.toggle("active", settings.integerScale);
    btnMute.textContent = settings.muted ? "Audio Off" : "Audio On";
    btnMute.classList.toggle("active", settings.muted);
    const useGl = loaded && settings.shaderPreset > 0 && glRenderer.available;
    screen.classList.toggle("hidden", !loaded || useGl);
    screenGl.classList.toggle("hidden", !useGl);
    emptyState.classList.toggle("hidden", loaded);
}

function layoutCanvas() {
    const rect = stage.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const availW = Math.max(1, Math.floor(rect.width));
    const availH = Math.max(1, Math.floor(rect.height));

    let dispW;
    let dispH;
    let backingW;
    let backingH;

    if (settings.integerScale) {
        const physW = Math.max(srcWidth, Math.floor(availW * dpr));
        const physH = Math.max(srcHeight, Math.floor(availH * dpr));
        const intScale = Math.max(1, Math.min(Math.floor(physW / srcWidth), Math.floor(physH / srcHeight)));
        backingW = srcWidth * intScale;
        backingH = srcHeight * intScale;
        dispW = backingW / dpr;
        dispH = backingH / dpr;
        currentScaleLabel = `${intScale}x (${srcWidth}×${srcHeight})`;
    } else {
        const ratio = Math.min(availW / srcWidth, availH / srcHeight);
        dispW = Math.max(1, Math.floor(srcWidth * ratio));
        dispH = Math.max(1, Math.floor(srcHeight * ratio));
        const nearestInt = Math.max(1, Math.round(ratio * dpr));
        backingW = srcWidth * nearestInt;
        backingH = srcHeight * nearestInt;
        currentScaleLabel = `Fit (${srcWidth}×${srcHeight})`;
    }

    if (screen.width !== backingW || screen.height !== backingH) {
        screen.width = backingW;
        screen.height = backingH;
    }
    if (screenGl.width !== backingW || screenGl.height !== backingH) {
        screenGl.width = backingW;
        screenGl.height = backingH;
    }
    screen.style.width = `${dispW}px`;
    screen.style.height = `${dispH}px`;
    screenGl.style.width = `${dispW}px`;
    screenGl.style.height = `${dispH}px`;
    ctx.imageSmoothingEnabled = false;
    ctx.webkitImageSmoothingEnabled = false;
    ctx.mozImageSmoothingEnabled = false;

    if (emu) {
        blitToScreen();
        setStatus(formatStatus());
    }
}

function blitToScreen() {
    if (settings.shaderPreset > 0 && glRenderer.available && cachedImageData) {
        if (wasmMemory && cachedImageData.data.buffer !== wasmMemory.buffer) {
            return;
        }
        glRenderer.render(cachedImageData.data, srcWidth, srcHeight, settings.shaderPreset);
        return;
    }
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(srcCanvas, 0, 0, srcWidth, srcHeight, 0, 0, screen.width, screen.height);
}

async function ensureAudio() {
    if (audioReady) {
        if (audioCtx && audioCtx.state === "suspended") {
            await audioCtx.resume();
        }
        return;
    }
    if (audioInitPromise) {
        await audioInitPromise;
        return;
    }
    audioInitPromise = (async () => {
        const AudioContextCtor = window.AudioContext || window.webkitAudioContext;
        if (!AudioContextCtor) {
            return;
        }
        const ctxAudio = new AudioContextCtor({ latencyHint: "interactive" });
        await ctxAudio.audioWorklet.addModule("./audio-worklet.js");
        const node = new AudioWorkletNode(ctxAudio, "accugb-audio-processor", {
            numberOfInputs: 0,
            numberOfOutputs: 1,
            outputChannelCount: [2],
        });
        node.connect(ctxAudio.destination);
        node.port.onmessage = (event) => {
            if (event.data && event.data.type === "level") {
                audioQueuedFrames = event.data.frames;
            }
        };
        node.port.postMessage({ type: "mute", value: settings.muted });
        audioCtx = ctxAudio;
        workletNode = node;
        audioReady = true;
        if (emu) {
            emu.set_sample_rate(ctxAudio.sampleRate);
        }
        if (ctxAudio.state === "suspended") {
            await ctxAudio.resume();
        }
    })().catch((err) => {
        console.error(err);
        audioInitPromise = null;
    });
    await audioInitPromise;
}

function clearAudioBuffer() {
    audioQueuedFrames = 0;
    if (workletNode) {
        workletNode.port.postMessage({ type: "clear" });
    }
}

function invalidateFrameView() {
    cachedBuffer = null;
    cachedPtr = 0;
    cachedLen = 0;
    cachedImageData = null;
}

function presentFrame() {
    const w = emu.frame_width();
    const h = emu.frame_height();
    const ptr = emu.frame_buffer_ptr();
    const len = emu.frame_buffer_len();
    const memBuf = wasmMemory.buffer;

    if (w !== srcWidth || h !== srcHeight) {
        srcWidth = w;
        srcHeight = h;
        srcCanvas.width = w;
        srcCanvas.height = h;
        srcCtx.imageSmoothingEnabled = false;
        cachedImageData = null;
        layoutCanvas();
    }

    if (
        !cachedImageData ||
        cachedBuffer !== memBuf ||
        cachedPtr !== ptr ||
        cachedLen !== len
    ) {
        const view = new Uint8ClampedArray(memBuf, ptr, len);
        cachedImageData = new ImageData(view, w, h);
        cachedBuffer = memBuf;
        cachedPtr = ptr;
        cachedLen = len;
    }

    srcCtx.putImageData(cachedImageData, 0, 0);
    blitToScreen();
}

function pollPrinterJobs() {
    if (!emu) {
        return;
    }
    const raw = emu.take_print_jobs();
    if (!raw || raw.length < 4) {
        return;
    }
    const view = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
    const count = view.getUint32(0, true);
    let offset = 4;
    for (let i = 0; i < count; i++) {
        if (offset + 12 > raw.length) {
            break;
        }
        const width = view.getUint32(offset, true);
        const height = view.getUint32(offset + 4, true);
        const byteLen = view.getUint32(offset + 8, true);
        offset += 12;
        if (offset + byteLen > raw.length || width === 0 || height === 0) {
            break;
        }
        const pixels = raw.slice(offset, offset + byteLen);
        offset += byteLen;

        const c = document.createElement("canvas");
        c.width = width;
        c.height = height;
        const cctx = c.getContext("2d");
        const img = new ImageData(new Uint8ClampedArray(pixels.buffer), width, height);
        cctx.putImageData(img, 0, 0);
        const dataUrl = c.toDataURL("image/png");

        if (printCount === 0) {
            printerGallery.innerHTML = "";
        }
        printCount++;
        const item = document.createElement("div");
        item.className = "print-item";
        const preview = document.createElement("img");
        preview.src = dataUrl;
        const dl = document.createElement("button");
        dl.type = "button";
        dl.className = "panel-btn";
        dl.textContent = `Save #${printCount}`;
        dl.addEventListener("click", () => {
            c.toBlob((blob) => {
                if (!blob) {
                    return;
                }
                const url = URL.createObjectURL(blob);
                const a = document.createElement("a");
                a.href = url;
                a.download = `${currentGameName || "accugb"}-print-${printCount}.png`;
                document.body.appendChild(a);
                a.click();
                a.remove();
                setTimeout(() => URL.revokeObjectURL(url), 1000);
            }, "image/png");
        });
        item.appendChild(preview);
        item.appendChild(dl);
        printerGallery.prepend(item);
        showNotice(`Printed #${printCount}`);
    }
}

function feedCameraSource(source, sw, sh) {
    if (!emu || !sw || !sh) {
        return;
    }
    const targetAspect = 128 / 120;
    const srcAspect = sw / sh;
    let sx = 0;
    let sy = 0;
    let cw = sw;
    let ch = sh;
    if (srcAspect > targetAspect) {
        cw = sh * targetAspect;
        sx = (sw - cw) / 2;
    } else {
        ch = sw / targetAspect;
        sy = (sh - ch) / 2;
    }
    camCtx.drawImage(source, sx, sy, cw, ch, 0, 0, 128, 120);
    const data = camCtx.getImageData(0, 0, 128, 120).data;
    const gray = new Uint8Array(128 * 120);
    for (let i = 0, p = 0; i < gray.length; i++, p += 4) {
        gray[i] = Math.round(data[p] * 0.299 + data[p + 1] * 0.587 + data[p + 2] * 0.114);
    }
    emu.set_camera_frame(gray);
}

function stopWebcam() {
    if (camStream) {
        for (const t of camStream.getTracks()) {
            t.stop();
        }
        camStream = null;
    }
    camVideo.srcObject = null;
    camVideo.classList.add("hidden");
    updateControls();
}

async function toggleWebcam() {
    if (camStream) {
        stopWebcam();
        return;
    }
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        showNotice("No webcam API");
        return;
    }
    try {
        camStream = await navigator.mediaDevices.getUserMedia({ video: { width: 320, height: 240 } });
        camVideo.srcObject = camStream;
        camVideo.classList.remove("hidden");
        updateControls();
    } catch {
        showNotice("Camera denied");
    }
}

function toggleWavRecording() {
    if (!emu) {
        return;
    }
    if (wavRecorder) {
        const wav = wavRecorder.stopAndEncode();
        wavRecorder = null;
        triggerDownload(`${currentGameName || "accugb"}.wav`, wav);
        showNotice("Saved .wav");
    } else {
        const sr = audioCtx ? audioCtx.sampleRate : 48000;
        wavRecorder = new WavRecorder(sr);
        showNotice("Recording WAV");
    }
    updateControls();
}

function pumpAudio() {
    const samples = emu.take_audio_samples();
    if (samples.length === 0) {
        return;
    }
    if (wavRecorder) {
        wavRecorder.push(samples);
    }
    if (!workletNode || effectiveSpeed() > 1) {
        return;
    }
    const copy = samples.buffer;
    workletNode.port.postMessage(copy, [copy]);
}

function syncButtons() {
    if (!emu) {
        return;
    }
    for (let i = 0; i < 8; i++) {
        const next = keyButtons.has(i) || touchButtons.has(i) || padButtons.has(i);
        if (next !== combinedButtons[i]) {
            combinedButtons[i] = next;
            emu.set_button(i, next);
        }
    }
}

function pollGamepad() {
    padButtons.clear();
    if (!navigator.getGamepads) {
        return;
    }
    const pads = navigator.getGamepads();
    for (const pad of pads) {
        if (!pad) {
            continue;
        }
        for (const [idx, btn] of GAMEPAD_MAP) {
            if (pad.buttons[idx] && pad.buttons[idx].pressed) {
                padButtons.add(btn);
            }
        }
        const ax = pad.axes[0] || 0;
        const ay = pad.axes[1] || 0;
        if (ax > 0.4) {
            padButtons.add(0);
        } else if (ax < -0.4) {
            padButtons.add(1);
        }
        if (ay < -0.4) {
            padButtons.add(2);
        } else if (ay > 0.4) {
            padButtons.add(3);
        }
    }
}

function releaseAllInputs() {
    keyButtons.clear();
    touchButtons.clear();
    padButtons.clear();
    for (const el of document.querySelectorAll(".t-btn.pressed")) {
        el.classList.remove("pressed");
    }
    syncButtons();
}

async function flushSramIfDirty() {
    if (!emu || !currentRomId || !emu.sram_dirty()) {
        return;
    }
    const data = emu.save_sram();
    if (data.length === 0) {
        return;
    }
    emu.clear_sram_dirty();
    try {
        await saveSram(currentRomId, data);
    } catch (err) {
        console.error(err);
    }
}

function loop(now) {
    requestAnimationFrame(loop);
    if (!emu) {
        lastTime = now;
        return;
    }

    pollGamepad();
    syncButtons();

    if (paused) {
        lastTime = now;
        return;
    }

    const dt = now - lastTime;
    lastTime = now;
    if (dt <= 0) {
        return;
    }

    const speed = effectiveSpeed();
    const scaledFrameMs = FRAME_MS / speed;
    let drift = 1.0;
    if (speed === 1 && audioReady && audioQueuedFrames > 0) {
        if (audioQueuedFrames < 2048) {
            drift = 1.004;
        } else if (audioQueuedFrames > 8192) {
            drift = 0.996;
        }
    }
    accumMs = Math.min(accumMs + dt * drift, Math.max(MAX_FRAME_ACCUM_MS, FRAME_MS * speed));
    let ranFrame = false;

    while (accumMs >= scaledFrameMs) {
        emu.run_frame();
        pumpAudio();
        accumMs -= scaledFrameMs;
        fpsFrames++;
        ranFrame = true;
    }

    if (ranFrame) {
        presentFrame();
        pollPrinterJobs();
    }

    if (camStream && camVideo.readyState >= 2 && now - lastCamCapture >= 100) {
        lastCamCapture = now;
        feedCameraSource(camVideo, camVideo.videoWidth, camVideo.videoHeight);
    }

    if (now - lastSramCheck >= 1000) {
        lastSramCheck = now;
        flushSramIfDirty();
    }

    if (now - fpsLastTime >= 500) {
        currentFps = (fpsFrames * 1000) / (now - fpsLastTime);
        fpsFrames = 0;
        fpsLastTime = now;
        setStatus(formatStatus());
        updateTitle();
    }
}

function togglePause() {
    if (!emu) {
        return;
    }
    paused = !paused;
    accumMs = 0;
    lastTime = performance.now();
    if (paused) {
        clearAudioBuffer();
        flushSramIfDirty();
    } else {
        fpsFrames = 0;
        fpsLastTime = performance.now();
    }
    setStatus(formatStatus());
    updateTitle();
    updateControls();
}

function stepFrame() {
    if (!emu) {
        return;
    }
    if (!paused) {
        paused = true;
        clearAudioBuffer();
    }
    pollGamepad();
    syncButtons();
    emu.run_frame();
    presentFrame();
    setStatus(formatStatus());
    updateTitle();
    updateControls();
}

function resetEmulator() {
    if (!emu) {
        return;
    }
    releaseAllInputs();
    emu.reset();
    applySettingsToEmu(emu);
    clearAudioBuffer();
    accumMs = 0;
    invalidateFrameView();
    emu.run_frame();
    presentFrame();
    showNotice("Reset", 1000);
    updateTitle();
    updateControls();
}

function cycleSpeed() {
    speedIdx = (speedIdx + 1) % SPEED_STEPS.length;
    if (effectiveSpeed() !== 1) {
        clearAudioBuffer();
    }
    setStatus(formatStatus());
    updateControls();
}

function toggleScale() {
    settings.integerScale = !settings.integerScale;
    persistSettings();
    layoutCanvas();
    updateControls();
}

function toggleMute() {
    settings.muted = !settings.muted;
    persistSettings();
    if (workletNode) {
        workletNode.port.postMessage({ type: "mute", value: settings.muted });
    }
    updateControls();
}

async function toggleFullscreen() {
    if (!document.fullscreenElement) {
        await stage.requestFullscreen().catch(() => {});
    } else {
        await document.exitFullscreen().catch(() => {});
    }
}

async function saveToSlot(slot) {
    if (!emu || !currentRomId) {
        return;
    }
    const bytes = emu.save_state();
    await saveStateSlot(currentRomId, slot, bytes);
    showNotice(`Saved slot ${slot}`);
}

async function loadFromSlot(slot) {
    if (!emu || !currentRomId) {
        return;
    }
    const bytes = await loadStateSlot(currentRomId, slot);
    if (!bytes) {
        showNotice(`Slot ${slot} empty`);
        return;
    }
    if (emu.load_state(bytes)) {
        invalidateFrameView();
        clearAudioBuffer();
        presentFrame();
        showNotice(`Loaded slot ${slot}`);
    } else {
        showNotice(`Slot ${slot} invalid`);
    }
}

async function loadRomBytes(bytes, fallbackName) {
    if (!wasmMemory) {
        setStatus("WASM not ready");
        return;
    }
    await ensureAudio();
    await flushSramIfDirty();
    try {
        const romId = await hashRom(bytes);
        const next = new Emulator(bytes, settings.hardwareMode, settings.bootMode);
        if (audioCtx) {
            next.set_sample_rate(audioCtx.sampleRate);
        }
        applySettingsToEmu(next);
        const savedSram = await loadSram(romId);
        if (savedSram && savedSram.length > 0) {
            next.load_sram(savedSram);
        }

        if (emu) {
            emu.free();
        }
        emu = next;
        currentRomId = romId;
        currentRomBytes = bytes;
        currentRomFileName = fallbackName || currentRomFileName;
        paused = false;
        accumMs = 0;
        combinedButtons.fill(false);
        keyButtons.clear();
        touchButtons.clear();
        invalidateFrameView();
        clearAudioBuffer();

        currentGameName = displayNameForFile(fallbackName) || emu.title() || "Untitled";
        srcWidth = emu.frame_width();
        srcHeight = emu.frame_height();
        srcCanvas.width = srcWidth;
        srcCanvas.height = srcHeight;
        srcCtx.imageSmoothingEnabled = false;
        layoutCanvas();
        emu.run_frame();
        presentFrame();
        lastTime = performance.now();
        fpsFrames = 0;
        fpsLastTime = lastTime;
        lastSramCheck = lastTime;
        setStatus(formatStatus());
        updateTitle();
        updateControls();
    } catch (err) {
        console.error(err);
        setStatus(`Load failed: ${err}`);
    }
}

async function handleFile(file) {
    if (!file) {
        return;
    }
    const buf = await file.arrayBuffer();
    await loadRomBytes(new Uint8Array(buf), file.name);
}

romInput.addEventListener("change", () => {
    const file = romInput.files && romInput.files[0];
    if (file) {
        handleFile(file);
    }
    romInput.value = "";
});

btnPause.addEventListener("click", togglePause);
btnStep.addEventListener("click", stepFrame);
btnReset.addEventListener("click", resetEmulator);
btnSpeed.addEventListener("click", cycleSpeed);
btnScale.addEventListener("click", toggleScale);
btnMute.addEventListener("click", () => {
    ensureAudio();
    toggleMute();
});
btnFullscreen.addEventListener("click", toggleFullscreen);
btnSaves.addEventListener("click", () => togglePanel(savesPanel, btnSaves));
btnTools.addEventListener("click", () => togglePanel(toolsPanel, btnTools));
btnSettings.addEventListener("click", () => togglePanel(settingsPanel, btnSettings));
btnKeys.addEventListener("click", () => togglePanel(keysPanel, btnKeys));
btnWav.addEventListener("click", toggleWavRecording);
optWorkboy.addEventListener("change", () => {
    if (emu) {
        emu.set_workboy_enabled(optWorkboy.checked);
    }
});
btnCamToggle.addEventListener("click", toggleWebcam);
inputCamImg.addEventListener("change", async () => {
    const file = inputCamImg.files && inputCamImg.files[0];
    inputCamImg.value = "";
    if (!file || !emu) {
        return;
    }
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
        feedCameraSource(img, img.naturalWidth, img.naturalHeight);
        URL.revokeObjectURL(url);
        showNotice("Loaded cam image");
    };
    img.onerror = () => {
        URL.revokeObjectURL(url);
        showNotice("Bad image");
    };
    img.src = url;
});

for (const el of document.querySelectorAll("[data-save-slot]")) {
    el.addEventListener("click", () => saveToSlot(Number(el.dataset.saveSlot)));
}
for (const el of document.querySelectorAll("[data-load-slot]")) {
    el.addEventListener("click", () => loadFromSlot(Number(el.dataset.loadSlot)));
}

btnExportSav.addEventListener("click", () => {
    if (!emu) {
        return;
    }
    const data = emu.save_sram();
    if (data.length === 0) {
        showNotice("No SRAM");
        return;
    }
    triggerDownload(`${currentGameName || "accugb"}.sav`, data);
    showNotice("Exported .sav");
});

inputImportSav.addEventListener("change", async () => {
    const file = inputImportSav.files && inputImportSav.files[0];
    inputImportSav.value = "";
    if (!file || !emu) {
        return;
    }
    const bytes = new Uint8Array(await file.arrayBuffer());
    emu.load_sram(bytes);
    if (currentRomId) {
        await saveSram(currentRomId, bytes);
    }
    showNotice("Imported .sav");
});

btnExportBess.addEventListener("click", () => {
    if (!emu) {
        return;
    }
    const data = emu.export_bess();
    triggerDownload(`${currentGameName || "accugb"}.bess`, data);
    showNotice("Exported BESS");
});

inputImportBess.addEventListener("change", async () => {
    const file = inputImportBess.files && inputImportBess.files[0];
    inputImportBess.value = "";
    if (!file || !emu) {
        return;
    }
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (emu.import_bess(bytes)) {
        invalidateFrameView();
        clearAudioBuffer();
        presentFrame();
        showNotice("Imported BESS");
    } else {
        showNotice("Invalid BESS");
    }
});

function redrawNow() {
    if (!emu) {
        return;
    }
    emu.redraw();
    invalidateFrameView();
    presentFrame();
}

function reloadCurrentRom() {
    if (!currentRomBytes) {
        return;
    }
    loadRomBytes(currentRomBytes, currentRomFileName);
}

optTheme.addEventListener("change", () => {
    settings.theme = optTheme.value;
    persistSettings();
    applyTheme(settings.theme);
});
optHardware.addEventListener("change", () => {
    settings.hardwareMode = Number(optHardware.value);
    persistSettings();
    reloadCurrentRom();
});
optBoot.addEventListener("change", () => {
    settings.bootMode = Number(optBoot.value);
    persistSettings();
    reloadCurrentRom();
});
optGbPal.addEventListener("change", () => {
    settings.gbPalette = Number(optGbPal.value);
    persistSettings();
    if (emu) {
        emu.set_gb_palette(settings.gbPalette);
        redrawNow();
    }
});
optGbcColor.addEventListener("change", () => {
    settings.gbcColor = Number(optGbcColor.value);
    persistSettings();
    if (emu) {
        emu.set_gbc_color_correction(settings.gbcColor);
        redrawNow();
    }
});
optShader.addEventListener("change", () => {
    settings.shaderPreset = Number(optShader.value);
    persistSettings();
    updateControls();
    if (emu) {
        layoutCanvas();
        blitToScreen();
    }
});
optBlend.addEventListener("change", () => {
    settings.frameBlend = Number(optBlend.value);
    persistSettings();
    if (emu) {
        emu.set_frame_blend(settings.frameBlend);
        redrawNow();
    }
});
optHighpass.addEventListener("change", () => {
    settings.highpass = Number(optHighpass.value);
    persistSettings();
    if (emu) {
        emu.set_highpass_mode(settings.highpass);
    }
});
optSgbBorder.addEventListener("change", () => {
    settings.sgbBorder = optSgbBorder.checked;
    persistSettings();
    if (emu) {
        emu.set_sgb_border(settings.sgbBorder);
        redrawNow();
    }
});

for (const el of document.querySelectorAll(".t-btn[data-btn]")) {
    const btn = Number(el.dataset.btn);
    const down = (e) => {
        e.preventDefault();
        ensureAudio();
        el.setPointerCapture(e.pointerId);
        touchButtons.add(btn);
        el.classList.add("pressed");
        syncButtons();
    };
    const up = (e) => {
        e.preventDefault();
        touchButtons.delete(btn);
        el.classList.remove("pressed");
        syncButtons();
    };
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    el.addEventListener("lostpointercapture", up);
}

stage.addEventListener("dragenter", (e) => {
    e.preventDefault();
    dragDepth++;
    dropOverlay.classList.add("visible");
});

stage.addEventListener("dragover", (e) => {
    e.preventDefault();
});

stage.addEventListener("dragleave", (e) => {
    e.preventDefault();
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) {
        dropOverlay.classList.remove("visible");
    }
});

stage.addEventListener("drop", (e) => {
    e.preventDefault();
    dragDepth = 0;
    dropOverlay.classList.remove("visible");
    const file = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
    if (file) {
        handleFile(file);
    }
});

window.addEventListener("resize", layoutCanvas);
document.addEventListener("fullscreenchange", layoutCanvas);
new ResizeObserver(layoutCanvas).observe(stage);

window.addEventListener("keydown", (e) => {
    if (e.target instanceof HTMLSelectElement || e.target instanceof HTMLInputElement) {
        return;
    }
    if (e.code === "Tab" && emu) {
        e.preventDefault();
        tabFastForward = true;
        clearAudioBuffer();
        updateControls();
        return;
    }
    if (e.code === "Space" && emu) {
        e.preventDefault();
        if (!e.repeat) {
            togglePause();
        }
        return;
    }
    if (e.code === "KeyF" && emu && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        stepFrame();
        return;
    }
    if (e.code === "KeyR" && emu && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        if (!e.repeat) {
            resetEmulator();
        }
        return;
    }
    if (e.code === "KeyM" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        if (!e.repeat) {
            ensureAudio();
            toggleMute();
        }
        return;
    }
    const slot = SLOT_KEYS[e.code];
    if (slot && emu && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        if (!e.repeat) {
            if (e.shiftKey) {
                saveToSlot(slot);
            } else {
                loadFromSlot(slot);
            }
        }
        return;
    }
    const btn = KEY_MAP[e.code];
    if (btn === undefined || !emu) {
        return;
    }
    e.preventDefault();
    keyButtons.add(btn);
    syncButtons();
});

window.addEventListener("keyup", (e) => {
    if (e.code === "Tab") {
        tabFastForward = false;
        updateControls();
        return;
    }
    const btn = KEY_MAP[e.code];
    if (btn === undefined || !emu) {
        return;
    }
    e.preventDefault();
    keyButtons.delete(btn);
    syncButtons();
});

window.addEventListener("blur", () => {
    tabFastForward = false;
    releaseAllInputs();
    updateControls();
});

window.addEventListener("pagehide", () => {
    flushSramIfDirty();
});

document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
        tabFastForward = false;
        releaseAllInputs();
        clearAudioBuffer();
        flushSramIfDirty();
    } else {
        lastTime = performance.now();
        accumMs = 0;
    }
});

async function start() {
    applySettingsToUi();
    layoutCanvas();
    updateTitle();
    updateControls();
    if ("serviceWorker" in navigator) {
        navigator.serviceWorker.register("./sw.js").catch(() => {});
    }
    if (navigator.storage && navigator.storage.persist) {
        navigator.storage.persist().catch(() => {});
    }
    try {
        const exports = await init();
        wasmMemory = exports.memory;
        setStatus("Ready");
        lastTime = performance.now();
        fpsLastTime = lastTime;
        requestAnimationFrame(loop);
    } catch (err) {
        console.error(err);
        setStatus(`Init failed: ${err}`);
    }
}

start();

const DB_NAME = "accugb-web";
const DB_VERSION = 1;
const STORE_SRAM = "sram";
const STORE_STATES = "states";

let dbPromise = null;

function openDb() {
    if (dbPromise) {
        return dbPromise;
    }
    dbPromise = new Promise((resolve, reject) => {
        const req = indexedDB.open(DB_NAME, DB_VERSION);
        req.onupgradeneeded = () => {
            const db = req.result;
            if (!db.objectStoreNames.contains(STORE_SRAM)) {
                db.createObjectStore(STORE_SRAM);
            }
            if (!db.objectStoreNames.contains(STORE_STATES)) {
                db.createObjectStore(STORE_STATES);
            }
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
    });
    return dbPromise;
}

function txGet(storeName, key) {
    return openDb().then(
        (db) =>
            new Promise((resolve, reject) => {
                const tx = db.transaction(storeName, "readonly");
                const req = tx.objectStore(storeName).get(key);
                req.onsuccess = () => resolve(req.result || null);
                req.onerror = () => reject(req.error);
            })
    );
}

function txPut(storeName, key, value) {
    return openDb().then(
        (db) =>
            new Promise((resolve, reject) => {
                const tx = db.transaction(storeName, "readwrite");
                tx.objectStore(storeName).put(value, key);
                tx.oncomplete = () => resolve();
                tx.onerror = () => reject(tx.error);
            })
    );
}

export async function hashRom(bytes) {
    if (crypto && crypto.subtle && crypto.subtle.digest) {
        const digest = await crypto.subtle.digest("SHA-256", bytes);
        const view = new Uint8Array(digest);
        let hex = "";
        for (let i = 0; i < 16; i++) {
            hex += view[i].toString(16).padStart(2, "0");
        }
        return hex;
    }
    let h = 2166136261;
    for (let i = 0; i < bytes.length; i++) {
        h ^= bytes[i];
        h = Math.imul(h, 16777619);
    }
    return `${(h >>> 0).toString(16)}-${bytes.length}`;
}

export async function loadSram(romId) {
    const data = await txGet(STORE_SRAM, romId);
    return data ? new Uint8Array(data) : null;
}

export async function saveSram(romId, bytes) {
    const copy = new Uint8Array(bytes);
    await txPut(STORE_SRAM, romId, copy.buffer);
}

export async function loadStateSlot(romId, slot) {
    const data = await txGet(STORE_STATES, `${romId}:slot:${slot}`);
    return data ? new Uint8Array(data) : null;
}

export async function saveStateSlot(romId, slot, bytes) {
    const copy = new Uint8Array(bytes);
    await txPut(STORE_STATES, `${romId}:slot:${slot}`, copy.buffer);
}

export function triggerDownload(filename, bytes) {
    const blob = new Blob([bytes], { type: "application/octet-stream" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
}

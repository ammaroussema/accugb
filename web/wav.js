export class WavRecorder {
    constructor(sampleRate) {
        this.sampleRate = sampleRate || 48000;
        this.chunks = [];
        this.totalSamples = 0;
        this.active = true;
    }

    push(samples) {
        if (!this.active || !samples || samples.length === 0) {
            return;
        }
        const copy = new Float32Array(samples);
        this.chunks.push(copy);
        this.totalSamples += copy.length;
    }

    stopAndEncode() {
        this.active = false;
        const sampleCount = this.totalSamples & ~1;
        const dataBytes = sampleCount * 2;
        const buf = new ArrayBuffer(44 + dataBytes);
        const view = new DataView(buf);

        const writeStr = (offset, str) => {
            for (let i = 0; i < str.length; i++) {
                view.setUint8(offset + i, str.charCodeAt(i));
            }
        };

        writeStr(0, "RIFF");
        view.setUint32(4, 36 + dataBytes, true);
        writeStr(8, "WAVE");
        writeStr(12, "fmt ");
        view.setUint32(16, 16, true);
        view.setUint16(20, 1, true);
        view.setUint16(22, 2, true);
        view.setUint32(24, this.sampleRate, true);
        view.setUint32(28, this.sampleRate * 4, true);
        view.setUint16(32, 4, true);
        view.setUint16(34, 16, true);
        writeStr(36, "data");
        view.setUint32(40, dataBytes, true);

        let offset = 44;
        let written = 0;
        for (const chunk of this.chunks) {
            for (let i = 0; i < chunk.length && written < sampleCount; i++) {
                const s = Math.max(-1, Math.min(1, chunk[i]));
                view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
                offset += 2;
                written++;
            }
        }
        this.chunks = [];
        this.totalSamples = 0;
        return new Uint8Array(buf);
    }
}

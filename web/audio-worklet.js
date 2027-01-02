class AccuGbAudioProcessor extends AudioWorkletProcessor {
    constructor() {
        super();
        this.capacity = 16384 * 2;
        this.buffer = new Float32Array(this.capacity);
        this.readIdx = 0;
        this.writeIdx = 0;
        this.count = 0;
        this.muted = false;
        this.lastL = 0;
        this.lastR = 0;
        this.reportCounter = 0;

        this.port.onmessage = (event) => {
            const msg = event.data;
            if (msg instanceof ArrayBuffer) {
                const samples = new Float32Array(msg);
                this.push(samples);
                return;
            }
            if (!msg || typeof msg !== "object") {
                return;
            }
            if (msg.type === "clear") {
                this.readIdx = 0;
                this.writeIdx = 0;
                this.count = 0;
                this.lastL = 0;
                this.lastR = 0;
            } else if (msg.type === "mute") {
                this.muted = Boolean(msg.value);
            }
        };
    }

    push(samples) {
        const len = samples.length & ~1;
        if (len === 0) {
            return;
        }
        const overflow = this.count + len - this.capacity;
        if (overflow > 0) {
            const drop = overflow & ~1;
            this.readIdx = (this.readIdx + drop) % this.capacity;
            this.count = Math.max(0, this.count - drop);
        }
        for (let i = 0; i < len; i += 2) {
            this.buffer[this.writeIdx] = samples[i];
            this.buffer[this.writeIdx + 1] = samples[i + 1];
            this.writeIdx += 2;
            if (this.writeIdx >= this.capacity) {
                this.writeIdx = 0;
            }
        }
        this.count += len;
    }

    process(_inputs, outputs) {
        const output = outputs[0];
        if (!output || output.length === 0) {
            return true;
        }
        const left = output[0];
        const right = output.length > 1 ? output[1] : null;
        const frames = left.length;

        for (let i = 0; i < frames; i++) {
            let l = 0;
            let r = 0;
            if (this.count >= 2) {
                l = this.buffer[this.readIdx];
                r = this.buffer[this.readIdx + 1];
                this.readIdx += 2;
                if (this.readIdx >= this.capacity) {
                    this.readIdx = 0;
                }
                this.count -= 2;
                this.lastL = l;
                this.lastR = r;
            } else {
                this.lastL *= 0.99;
                this.lastR *= 0.99;
                l = this.lastL;
                r = this.lastR;
            }

            if (this.muted) {
                left[i] = 0;
                if (right) {
                    right[i] = 0;
                }
            } else {
                left[i] = l;
                if (right) {
                    right[i] = r;
                }
            }
        }

        this.reportCounter += frames;
        if (this.reportCounter >= 4800) {
            this.reportCounter = 0;
            this.port.postMessage({ type: "level", frames: this.count >> 1 });
        }

        return true;
    }
}

registerProcessor("accugb-audio-processor", AccuGbAudioProcessor);

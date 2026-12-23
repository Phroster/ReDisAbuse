import { imported, sound } from './sounds.js';

// Decode once per sound. Each shot gets a new source so its tail survives a volley.
const buffers = new Map(), effects = new Set(), loops = new Map();
let context, master, paused = false, hidden = false;

// The DOS mixer summed every effect at full volume. Match its drive, but round off the peaks
// where it would have clipped. The shaper only takes -1 to 1, so scale a louder mix to fit.
function createMaster() {
    const range = 8, drive = 1.35, knee = 0.65, curve = new Float32Array(16385);
    for (let i = 0; i < curve.length; i++) {
        const x = (2*i/(curve.length-1) - 1) * range;
        const size = Math.abs(x) * drive;
        curve[i] = Math.sign(x) * (size > knee ? knee + (1-knee) * Math.tanh((size-knee)/(1-knee)) : size);
    }
    const input = new GainNode(context, {gain:1/range});
    input.connect(new WaveShaperNode(context, {curve})).connect(context.destination);
    return input;
}

function clip(name) {
    if (!buffers.has(name)) {
        buffers.set(name, sound(name).then(bytes => context.decodeAudioData(bytes)).catch(error => {
            console.warn(name, error);
            buffers.delete(name);
            return null;
        }));
    }
    return buffers.get(name);
}

function sync() {
    if (!context) return;
    if (hidden || paused) context.suspend().catch(console.warn);
    else context.resume().catch(console.warn);
}

export function unlock() {
    if (!window.AudioContext) return;
    try {
        context = new AudioContext();
        master = createMaster();
        sync();
        for (const name of ['discharge-0.wav','antshot-0.wav','button-0.wav'])
            if (imported(name)) clip(name);
    } catch (error) { console.warn(error); }
}

/** Drop everything decoded from the last import. */
export function forget() {
    buffers.clear();
}

export function visibility(value) {
    hidden = value;
    sync();
}

function createVoice(name, repeat) {
    const source = context.createBufferSource();
    const gain = context.createGain();
    const pan = context.createStereoPanner();
    source.loop = repeat;
    source.connect(gain).connect(pan).connect(master);
    const voice = {source, gain, pan, stopped:false};
    clip(name).then(buffer => {
        if (voice.stopped) return;
        if (!buffer) {
            effects.delete(voice);
            loops.delete(name);
            return;
        }
        source.buffer = buffer;
        source.start();
    });
    return voice;
}

function setMix(voice, pan, gain, pitch) {
    voice.gain.gain.value = gain;
    voice.pan.pan.value = 2*pan-1;
    voice.source.playbackRate.value = pitch;
}

function stop(voice) {
    voice.stopped = true;
    if (voice.source.buffer) voice.source.stop();
    voice.source.disconnect();
}

export const audio = {
    effect(name, pan, gain, pitch) {
        if (!context) return;
        const voice = createVoice(name, false);
        effects.add(voice);
        voice.source.onended = () => effects.delete(voice);
        setMix(voice, pan, gain, pitch);
    },
    loop(name, pan, gain, pitch) {
        if (!context) return;
        let voice = loops.get(name);
        if (gain === 0) {
            if (voice) stop(voice);
            loops.delete(name);
            return;
        }
        if (!voice) {
            voice = createVoice(name, true);
            loops.set(name, voice);
        }
        setMix(voice, pan, gain, pitch);
    },
    stopEffects() {
        for (const voice of effects) stop(voice);
        effects.clear();
    },
    pause(value) {
        paused = value;
        sync();
    }
};

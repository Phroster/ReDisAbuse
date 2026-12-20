// Decode once per sound. Each shot gets a new source so its tail survives a volley.
const buffers = new Map(), effects = new Set(), loops = new Map();
let context, paused = false, hidden = false;

function clip(name) {
    if (!buffers.has(name)) {
        buffers.set(name, fetch('./Sounds/' + name).then(response => {
            if (!response.ok) throw new Error(response.statusText);
            return response.arrayBuffer();
        }).then(bytes => context.decodeAudioData(bytes)).catch(error => {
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
        sync();
        for (const name of ['glitch','discharge','concrete0','concrete1','concrete2','turretshot'])
            clip(name + '.wav');
    } catch (error) { console.warn(error); }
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
    source.connect(gain).connect(pan).connect(context.destination);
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

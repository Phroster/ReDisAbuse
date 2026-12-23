import { dotnet } from './_framework/dotnet.js';
import { audio, forget, unlock, visibility } from './audio.js';
import { controls } from './input.js';
import { file, imported, keepFile, openSounds, soundStore } from './sounds.js';

const canvas = document.querySelector('canvas');
const button = document.querySelector('button');
const ctx = canvas.getContext('2d', { alpha:false });
const { width, height } = canvas;
const frame = ctx.createImageData(width, height);
const output = new Uint32Array(frame.data.buffer);
const images = {};
const picker = document.querySelector('input');
let runtime, game;

function warning(message) {
    document.querySelector('#warning').textContent = message;
}

async function decode(name, url) {
    const img = new Image();
    img.src = url;
    await img.decode();
    const surface = document.createElement('canvas');
    const title = name === 'title';
    surface.width = title ? width : img.width;
    surface.height = title ? height : img.height;
    const c = surface.getContext('2d');
    const scale = surface.width / img.width;
    const offset = Math.trunc((surface.height - Math.round(img.height * scale)) / 2);
    c.translate(0, offset);
    c.scale(scale, scale);
    c.imageSmoothingQuality = 'high';
    c.drawImage(img, 0, 0);
    if (title) {
        c.font = '25px sans-serif';
        c.textAlign = 'center';
        c.letterSpacing = '6px';
        c.fillStyle = '#c5cfd6';
        c.fillText('YOU WERE NEVER IN CONTROL.', 484, 550);
    }
    const bytes = c.getImageData(0, 0, surface.width, surface.height).data;
    for (let i=0; i<bytes.length; i+=4) {
        const r = bytes[i];
        bytes[i] = bytes[i+2];
        bytes[i+2] = r;
    }
    images[name] = {bytes, offset, size:img.width};
}

const prefix = 'disabuse.v1.';

// A disc image unlocks the game. Windows' instruments add the music, before or after the disc.
async function insert(chosen) {
    try {
        for (const item of chosen) {
            const name = /\.dls$/i.test(item.name) ? 'instruments' : 'disc';
            // Copy the contents, because a browser can refuse to store a file from a system folder.
            const copy = new Blob([await item.arrayBuffer()]);
            await keepFile(name, copy).catch(console.warn);
        }
        const disc = file('disc'), instruments = file('instruments');
        if (!chosen.length || !disc) return;
        const read = async blob => new Uint8Array(blob ? await blob.arrayBuffer() : 0);
        game.Insert(await read(disc), await read(instruments));
    } catch (error) {
        console.error(error);
        warning('Could not read that file.');
    }
}
picker.onchange = () => {
    insert([...picker.files]);
    picker.value = '';
};
window.addEventListener('dragover', e => e.preventDefault());
window.addEventListener('drop', e => {
    e.preventDefault();
    if (game) insert([...e.dataTransfer.files]);
});

const host = {
    ...audio,
    ...soundStore(saved => {
        forget();
        warning(imported('song_title-0.wav') ? '' : 'For the music, drop gm.dls from Windows\\System32\\drivers here.');
        saved.catch(() => warning('Storage unavailable. You will need your disc again next time.'));
    }),
    chooseDisc: () => picker.click(),
    image(name, address) {
        const img = images[name];
        if (!address) return img.size;
        runtime.localHeapViewU8().set(img.bytes, address);
        return img.offset;
    },
    save(file, value) {
        try { localStorage.setItem(prefix + file, Date.now() + ':' + value); }
        catch { warning('Storage unavailable. Saves last only until you close this page.'); }
    },
    load(file) {
        try { return localStorage.getItem(prefix + file) ?? ''; }
        catch { return ''; }
    }
};

function fail(e) {
    console.error(e.stack ?? e);
    document.querySelector('section').hidden = false;
    button.disabled = false;
    button.textContent = 'RETRY';
    button.onclick = () => location.reload();
    warning('Could not run ReDisAbuse. Reload to try again.');
}

async function init() {
    [runtime] = await Promise.all([dotnet.create(), decode('title','Title.png'), decode('coffee','Coffee.png'), openSounds()]);
    runtime.setModuleImports('host', host);
    game = (await runtime.getAssemblyExports('Browser.dll')).Disabuse.BrowserGame;
    game.Start();
    button.textContent = '▶ PLAY';
    button.disabled = false;
    button.focus({preventScroll:true});
    button.onclick = () => {
        unlock();
        document.querySelector('section').hidden = true;
        canvas.parentElement.classList.add('crt');
        canvas.focus();
        const poll = controls(game, canvas);
        let last = 0;
        document.addEventListener('visibilitychange', () => {
            last = 0;
            visibility(document.hidden);
        });
        function draw(now) {
            try {
                const tick = Math.round(now * 0.06);
                if (!document.hidden && tick !== last) {
                    poll();
                    const address = game.Tick(last ? Math.min(6,tick-last)/60 : 1/60) >>> 0;
                    last = tick;
                    const pixels = new Uint32Array(runtime.localHeapViewU8().buffer, address, output.length);
                    for (let i=0; i<pixels.length; i++) {
                        const c = pixels[i];
                        output[i] = 0xff000000 | (c & 0xff00) | ((c & 255) << 16) | ((c >>> 16) & 255);
                    }
                    ctx.putImageData(frame,0,0);
                }
                requestAnimationFrame(draw);
            } catch (e) { fail(e); }
        }
        requestAnimationFrame(draw);
    };
}
init().catch(fail);

const keys = { ArrowUp:'Up', ArrowDown:'Down', ArrowLeft:'Left', ArrowRight:'Right',
    Enter:'Enter', NumpadEnter:'Enter', Escape:'Escape', Space:'Space', Comma:'OemComma',
    Period:'OemPeriod', F9:'F9' };

export function controls(game, canvas) {
    const held = new Set();
    const key = e => keys[e.code] ?? (/^Key[A-Z]$/.test(e.code) ? e.code.slice(3) : null);
    window.addEventListener('keydown', e => {
        if (e.code === 'Enter' && (e.altKey || e.metaKey)) {
            e.preventDefault();
            if (!e.repeat) {
                const change = document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen();
                change.catch(console.warn);
            }
            return;
        }
        if (e.ctrlKey || e.altKey || e.metaKey) return;
        if (e.code === 'F2') {
            e.preventDefault();
            if (!e.repeat) canvas.parentElement.classList.toggle('crt');
            return;
        }
        if (!key(e)) return;
        e.preventDefault();
        if (!e.repeat) game.Input(key(e), true, false);
    });
    window.addEventListener('keyup', e => {
        if (key(e)) game.Input(key(e), false, false);
    });
    window.addEventListener('blur', () => {
        held.clear();
        game.Clear();
    });

    function pointer(e) {
        if (e.type === 'pointerdown') canvas.setPointerCapture(e.pointerId);
        const rect = canvas.getBoundingClientRect();
        const x = Math.floor((e.clientX-rect.left) * canvas.width/rect.width);
        const y = Math.floor((e.clientY-rect.top) * canvas.height/rect.height);
        game.Pointer(x, y, e.buttons, e.type === 'pointerdown');
    }
    for (const event of ['pointermove','pointerdown','pointerup','pointercancel'])
        canvas.addEventListener(event, pointer);
    canvas.oncontextmenu = e => e.preventDefault();
    canvas.addEventListener('wheel', e => {
        e.preventDefault();
        game.Wheel(-Math.sign(e.deltaY));
    }, {passive:false});

    function button(name, down) {
        if (down === held.has(name)) return;
        if (down) held.add(name);
        else held.delete(name);
        game.Input(name, down, true);
    }
    return () => {
        if (!document.hasFocus()) return;
        const pad = navigator.getGamepads?.().find(p => p?.mapping === 'standard');
        if (!pad && !held.size) return;
        const pressed = i => !!pad?.buttons[i]?.pressed;
        const [x,y,rx,ry] = pad?.axes ?? [0,0,0,0];
        button('Left', pressed(14) || x < -.37);
        button('Right', pressed(15) || x > .37);
        button('Up', pressed(12) || -y > Math.max(.61, Math.abs(x)*1.35));
        button('Down', pressed(13) || y > .37);
        button('LeftShift', pressed(4));
        button('RightShift', pressed(5));
        button('LeftCtrl', pressed(2) || pressed(7));
        button('Tab', pressed(1) || pressed(6));
        button('Space', pressed(3));
        button('Enter', pressed(0));
        button('P', pressed(9));
        button('Escape', pressed(8));
        const strength = Math.hypot(rx, ry);
        if (strength > .28) game.Aim(rx/strength, ry/strength);
    };
}

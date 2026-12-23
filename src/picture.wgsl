// Puts the game's picture on the window, with clean pixels at any size or through the tube of an
// old monitor.
//
// The tube is the one of Disabuse. Its filter comes from DTC.Core's CrtMask, with this header:
// Code authored by Dean Edis (DeanTheCoder).
// Anyone is free to copy, modify, use, compile, or distribute this software,
// either in source code form or as a compiled binary, for any purpose.
// If you modify the code, please retain this copyright header.
// THE SOFTWARE IS PROVIDED AS IS, WITHOUT WARRANTY OF ANY KIND.

struct Setup {
    window: vec2f,
    picture: vec2f,
    // 1 for the old monitor.
    tube: f32,
    // How many lines the old monitor has.
    lines: f32,
    // Brings up the dark colours when it is below 1.
    gamma: f32,
    unused: f32,
}

@group(0) @binding(0) var<uniform> setup: Setup;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    return vec4f(p, 0.0, 1.0);
}

// The picture with clean edges between its pixels, for a place on the window.
fn sharp(at: vec2f, scale: f32) -> vec3f {
    let p = at / scale;
    let seam = floor(p + 0.5);
    let q = seam + clamp((p - seam) * scale, vec2f(-0.5), vec2f(0.5));
    return textureSampleLevel(picture, smooth_sampler, q / setup.picture, 0.0).rgb;
}

fn to_light(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

fn to_color(light: vec3f) -> vec3f {
    let l = max(light, vec3f(0.0001));
    return select(1.055 * pow(l, vec3f(1.0 / 2.4)) - 0.055, light * 12.92, light <= vec3f(0.0031308));
}

fn pixel(x: f32, y: f32) -> vec3f {
    let last = setup.picture - 1.0;
    return textureLoad(picture, vec2i(clamp(vec2f(x, y), vec2f(0.0), last)), 0).rgb;
}

// `at` counts whole pixels of the window from the corner of the picture, which is `size` large.
fn tube(at: vec2f, size: vec2f) -> vec3f {
    let fade = 0.7 + 0.3 * smoothstep(2.0, 3.0, size.y / setup.picture.y);
    // Softens just the seam between two pixels of a row.
    let place = (at.x + 0.5) * setup.picture.x / size.x - 0.5;
    let left = floor(place);
    let part = place - left;
    let t = clamp((part - 0.14) / 0.72, 0.0, 1.0);
    let nearest = select(1.0, 0.0, part < 0.5);
    let weight = nearest + fade * (t * t * (3.0 - 2.0 * t) - nearest);
    let row = floor((at.y + 0.5) * setup.picture.y / size.y);
    let light = mix(to_light(pixel(left, row)), to_light(pixel(left + 1.0, row)), weight);
    // Darkens the last row of each line, and shares the lost light among the others.
    let dark = floor((at.y + 1.0) * setup.lines / size.y) != floor(at.y * setup.lines / size.y);
    let beam = 1.0 + 0.144 * (setup.lines / size.y - select(0.0, 1.0, dark));
    // The red, green and blue stripes.
    let stripe = u32(at.x) % 3u;
    let mask = select(vec3f(1.0 - 0.05 * fade), vec3f(1.0 + 0.10 * fade), vec3u(0u, 1u, 2u) == vec3u(stripe));
    // Eases off near white, where the beam has no room to grow.
    return to_color(light + (beam * mask - 1.0) * min(light, (1.0 - light) / 0.28));
}

@fragment
fn paint(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let scale = min(setup.window.x / setup.picture.x, setup.window.y / setup.picture.y);
    let size = max(round(setup.picture * scale), vec2f(1.0));
    let p = at.xy - floor((setup.window - size) * 0.5);
    if (any(p < vec2f(0.0)) || any(p >= size)) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    var color: vec3f;
    if (setup.tube > 0.5 && scale >= 1.99) {
        color = tube(floor(p), size);
    } else {
        color = sharp(p, size.x / setup.picture.x);
    }
    if (setup.gamma != 1.0) {
        color = pow(max(color, vec3f(0.0001)), vec3f(setup.gamma));
    }
    return vec4f(color, 1.0);
}

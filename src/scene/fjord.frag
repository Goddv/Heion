// A fjord, painted once at dusk and once in the morning, and what moves in it.
// The land is the picture's own. The water, the mist and the stars are drawn
// here, over it.
uniform vec4 view;
uniform float scale;
uniform vec4 corner;
uniform float time;
uniform float intro;
uniform float there;
uniform vec3 pointer;
uniform vec3 ripple;
uniform float sun;
uniform float stars;
// How far the morning has come, from 0 to 1.
uniform float day;
// Where the picture is on the page, in points: its corner and its size.
uniform vec4 plate;
uniform sampler2D dusk;
uniform sampler2D morning;
out vec4 colour;

// Where the water meets the land, and the light on it, as shares of the picture.
const float SHORE = 0.879;
const vec2 LIGHT = vec2(0.48, 0.778);

// Mirror the same two folds in the water. As the surface tilts, a different
// part of the sky comes into view. Keep the centre clear for the clock.
vec3 northernLights(vec2 uv, float deep, float wave, float daylight) {
    bool reflection = deep > 0.0;
    if (reflection) {
        uv.y = 0.54 - deep * 0.37 + wave * 0.18;
        uv.x += wave * 0.045;
    }
    if (uv.y > 0.63) return vec3(0.0);
    float t = time * 0.20;
    float a = (uv.x - 0.5) * 2.65;
    float h = (0.50 - abs(a) * 0.105 + 0.065 * sin(a * 4.0 + t) - uv.y) / 0.54;
    vec3 veil = curtain(a, h, 1.7, t, 1.0, 1.0)
              + curtain(a * 1.25 + 0.6, h * 1.18, 4.9, t * 0.8, 1.0, 0.9) * 0.62;
    float glow = exp(-5.0 * (h - 0.18) * (h - 0.18));
    float strength = reflection ? 0.36 * smoothstep(0.0, 0.14, deep)
                                : 1.0 - 0.62 * exp(-a * a * 5.0);
    vec3 light = sqrt(veil) * 0.44 + high * glow * 0.12;
    return light * strength * mix(1.0, 0.42, daylight)
        * (1.0 - smoothstep(0.48, 0.63, uv.y));
}

float ease(float t) {
    t = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - t * t * t * t;
}

// The page's own rounded corners, so the picture ends where the page does.
float mask(vec2 p, vec2 size) {
    vec2 q = p - size * 0.5;
    float r = q.x < 0.0 ? (q.y < 0.0 ? corner.x : corner.w) : (q.y < 0.0 ? corner.y : corner.z);
    vec2 d = abs(q) - size * 0.5 + r;
    float edge = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
    return clamp(0.5 - edge * scale, 0.0, 1.0);
}

// At most one star in each cell, somewhere inside it.
float field(vec2 p, float cell, float chance, float seed) {
    vec2 at = p / cell;
    vec2 id = floor(at);
    float pick = hash(id + seed);
    if (pick > chance) return 0.0;
    vec2 spot = vec2(hash(id + seed + 7.3), hash(id + seed + 3.1)) * 0.7 + 0.15;
    float far = length(at - id - spot) * cell;
    float big = 0.42 + 0.62 * hash(id + seed + 11.7);
    float blink = 0.55 + 0.45 * sin(time * (0.5 + 1.5 * hash(id + seed + 5.9)) + pick * 400.0);
    return (exp(-far * far / (big * big)) + exp(-far / (big * 3.0)) * 0.13)
        * blink * (0.25 + 0.75 * hash(id + seed + 2.2));
}

vec3 picture(vec2 uv, float share) {
    vec3 col = vec3(0.0);
    if (day < 1.0) col += texture(dusk, uv).rgb * (1.0 - share);
    if (day > 0.0) col += texture(morning, uv).rgb * share;
    return col;
}

void main() {
    vec2 size = view.zw / scale;
    vec2 at = gl_FragCoord.xy - view.xy;
    vec2 p = vec2(at.x, view.w - at.y) / scale;
    vec2 lean = pointer.z * (pointer.xy / size - 0.5);

    // It opens a little nearer, and draws back as the light comes up.
    vec2 uv = (p - plate.xy) / plate.zw;
    uv = LIGHT + (uv - LIGHT) / (1.0 + 0.05 * (1.0 - ease(intro / 3.0)));
    // What is near leans further than what is far.
    uv += lean * vec2(10.0, 5.0) * mix(0.22, 1.0, smoothstep(0.48, 0.90, uv.y)) / plate.zw;

    // The water lies flat, so its waves close up towards the far shore.
    float deep = (uv.y - SHORE) / (1.0 - SHORE);
    float wet = smoothstep(0.0, 0.05, deep);
    float far = 1.0 / (max(deep, 0.0) + 0.09);
    vec2 sea = vec2((uv.x - LIGHT.x) * far, far);
    float swell = 0.0;
    float chop = 0.0;
    float glint = 0.0;
    if (wet > 0.0) {
        swell = noise(vec2(sea.x * 3.2, sea.y * 21.0 + time * 0.60)) - 0.5;
        chop = noise(vec2(sea.x * 9.0 + 5.0, sea.y * 58.0 + time * 1.15)) - 0.5;
        glint = pow(noise(vec2(sea.x * 62.0, sea.y * 34.0 + time * 1.3)), 9.0);
    }

    // A click sends a ring out over it, and only light through the air.
    float ring = 0.0;
    float push = 0.0;
    if (ripple.z >= 0.0 && ripple.z < 2.2) {
        float life = 1.0 - ripple.z / 2.2;
        life *= life;
        vec2 off = (p - ripple.xy) * vec2(1.0, mix(1.0, 2.6, wet));
        float edge = (length(off) - ripple.z * 420.0) / mix(24.0, 34.0, wet);
        ring = exp(-edge * edge) * life;
        push = -edge * ring;
    }
    vec2 moved = vec2(swell * 0.0060 + chop * 0.0044, swell * 0.0046 + chop * 0.0030) * sqrt(max(deep, 0.0));
    moved.y += push * 0.010;
    vec2 seen = uv + moved * wet;
    seen.y = mix(seen.y, max(seen.y, SHORE + 0.002), wet);

    // The morning starts at the light and spreads; the night comes back the
    // same way.
    float away = length((uv - LIGHT) * vec2(1.0, 1.15));
    float share = smoothstep(0.0, 1.0, day * 1.9 - away * 1.1);
    if (day <= 0.0) share = 0.0;
    if (day >= 1.0) share = 1.0;

    vec3 col = picture(seen, share);
    // Stretched over more pixels than it has, it is brought back into focus.
    vec2 texel = 1.0 / vec2(textureSize(dusk, 0));
    float crisp = clamp(plate.z * scale * texel.x - 1.0, 0.0, 1.0) * 0.55;
    if (crisp > 0.0) {
        vec3 soft = picture(seen + vec2(texel.x, 0.0), share) + picture(seen - vec2(texel.x, 0.0), share)
            + picture(seen + vec2(0.0, texel.y), share) + picture(seen - vec2(0.0, texel.y), share);
        col += (col - soft * 0.25) * crisp;
    }

    vec3 aurora = northernLights(uv, deep, swell + chop * 0.5 + push, share);
    col += aurora * (1.0 - col);

    // The light breaks up where it lies on the water.
    float bright = dot(col, vec3(0.3, 0.5, 0.2));
    glint *= smoothstep(0.45, 0.95, bright) * wet * sqrt(max(deep, 0.0));
    col += glint * mix(mix(high, vec3(1.0), 0.56), vec3(0.42, 0.38, 0.28), share);

    // Mist drifts along the far shore.
    float bank = (uv.y - 0.837) / (uv.y > 0.837 ? 0.022 : 0.040);
    if (abs(bank) < 2.6) {
        float wide = plate.z / plate.w;
        float drift = noise(vec2(uv.x * wide * 3.2 - time * 0.020, uv.y * 17.0)) * 0.62
            + noise(vec2(uv.x * wide * 8.5 - time * 0.043, uv.y * 41.0 + 4.0)) * 0.38;
        float mist = exp(-bank * bank) * smoothstep(0.30, 0.80, drift);
        col = mix(col, mix(mix(mid, vec3(0.84), 0.48), vec3(1.0, 0.95, 0.90), share), mist * 0.28);
    }

    // Stars, where the sky is dark enough for them.
    if (share < 1.0 && uv.y < 0.5) {
        float sky = field(p + lean * 5.0, 76.0, 0.34, 1.0) + field(p + lean * 3.0, 47.0, 0.26, 21.0) * 0.50;
        col += sky * vec3(0.86, 0.92, 1.0) * (1.0 - smoothstep(0.16, 0.50, uv.y)) * (1.0 - share)
            * stars * ease((intro - 1.0) / 2.0);
    }

    col = mix(col, mix(mid, vec3(1.0), 0.35), ring * mix(0.12, 0.20, wet));

    // Sunrise, over the far shore.
    if (sun > 0.0) {
        vec2 off = (uv - LIGHT) * plate.zw;
        float reach = length(off * vec2(0.72, 1.0));
        float glow = exp(-reach / 34.0) * 0.75 + exp(-reach / 130.0) * 0.42 + exp(-reach / 420.0) * 0.20;
        float streak = exp(-abs(off.y) / 3.0) * exp(-abs(off.x) / 320.0) * 0.45;
        vec3 warm = mix(vec3(1.0, 0.80, 0.70), vec3(1.0, 0.94, 0.80), share);
        col = mix(col, warm, clamp((glow + streak) * sun, 0.0, 1.0));
    }

    // The first light is on the far shore, and the rest comes up out of it.
    vec3 ground = mix(vec3(0.043, 0.098, 0.169), vec3(0.478, 0.655, 0.847), step(0.5, day));
    float front = ease(intro / 2.6) * 2.1;
    col = mix(col, ground, smoothstep(front - 0.8, front, away));

    // Half a step of noise, or a sky this even shows its bands.
    col += (hash(gl_FragCoord.xy * 0.7131) - 0.5) / 130.0;
    float inside = mask(p, size) * there;
    colour = vec4(clamp(col, 0.0, 1.0) * inside, inside);
}

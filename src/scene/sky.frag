// The sky, the planet and everything on it, for both scenes.
uniform vec4 view;
uniform float scale;
uniform vec4 corner;
uniform float time;
uniform float intro;
uniform int kind;
uniform float light;
uniform vec3 low;
uniform vec3 mid;
uniform vec3 high;
uniform vec3 planet;
uniform vec3 pointer;
uniform vec3 ripple;
uniform float sun;
uniform float stars;
uniform float there;
uniform sampler2D haze;
out vec4 colour;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

// Both sides of a ring are lit. GLSL pow is undefined for negative bases.
float bell(float x) {
    return exp(-x * x);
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

// One depth of stars: at most one in each cell, somewhere inside it.
float field(vec2 p, float cell, float chance, float seed) {
    vec2 at = p / cell;
    vec2 id = floor(at);
    float pick = hash(id + seed);
    if (pick > chance) return 0.0;
    vec2 spot = vec2(hash(id + seed + 7.3), hash(id + seed + 3.1)) * 0.7 + 0.15;
    float far = length(at - id - spot) * cell;
    float big = 0.45 + 0.75 * hash(id + seed + 11.7);
    float blink = 0.62 + 0.38 * sin(time * (0.6 + 1.7 * hash(id + seed + 5.9)) + pick * 400.0);
    float dot_ = exp(-far * far / (big * big));
    float bloom = exp(-far / (big * 3.2)) * 0.16;
    return (dot_ + bloom) * blink * (0.35 + 0.65 * hash(id + seed + 2.2));
}

// Now and then, one falls.
float meteor(vec2 p, vec2 size) {
    const float EVERY = 9.0;
    float turn = floor(time / EVERY);
    float t = (time - turn * EVERY) / 0.95;
    if (t > 1.0 || turn < 1.0) return 0.0;
    vec2 from = vec2(0.15 + 0.7 * hash(vec2(turn, 1.7)), 0.06 + 0.22 * hash(vec2(turn, 5.1))) * size;
    float turnTo = 0.35 + 0.35 * hash(vec2(turn, 9.4));
    vec2 dir = vec2(hash(vec2(turn, 2.9)) > 0.5 ? cos(turnTo) : -cos(turnTo), sin(turnTo));
    vec2 rel = p - from - dir * 420.0 * t;
    float behind = -dot(rel, dir);
    float aside = length(rel + dir * behind);
    if (behind < -4.0 || behind > 150.0) return 0.0;
    float tail = exp(-max(behind, 0.0) / 46.0) * smoothstep(-4.0, 0.0, behind);
    return tail * exp(-aside * aside / 1.3) * sin(t * 3.14159) * 0.9;
}

vec3 shoulder(vec3 c) {
    vec3 over = max(c - 0.72, 0.0);
    return min(c, 0.72) + 0.28 * (1.0 - exp(-over / 0.28));
}

vec3 horizon(vec2 p, vec2 size, vec2 uv) {
    vec2 centre = vec2(planet.x, planet.y + planet.z);
    vec2 rel = p - centre;
    float reach = length(rel);
    float d = reach - planet.z;
    vec2 away = rel / reach;
    float across = rel.x / (size.x * 0.5);
    float front = ease(intro / 1.3) * 1.55;
    float lit = 1.0 - smoothstep(front - 0.45, front, abs(across));
    float heat = exp(-across * across * 3.0);
    float breath = 0.93 + 0.07 * sin(time * 0.7);
    vec4 air = texture(haze, uv);
    vec3 aurora = air.rgb * air.rgb;
    float above = clamp(d / max(planet.y, 1.0), 0.0, 1.0);

    // A click travels out along the rim, and faintly through the sky.
    float ring = 0.0;
    float wave = 0.0;
    if (ripple.z >= 0.0 && ripple.z < 1.7) {
        float life = 1.0 - ripple.z / 1.7;
        life *= life;
        ring = bell((abs(p.x - ripple.x) - ripple.z * 640.0) / 42.0) * life;
        wave = bell((length(p - ripple.xy) - ripple.z * 640.0) / 26.0) * life;
    }

    vec3 col;
    if (light < 0.5) {
        vec3 space = mix(vec3(0.026, 0.045, 0.078), vec3(0.016, 0.024, 0.047), smoothstep(0.0, 0.75, above));
        if (d > 0.0) {
            col = space;
            vec2 drift = pointer.z * (pointer.xy - size * 0.5) / size;
            float sky = field(p + drift * 22.0 + vec2(time * 0.55, 0.0), 46.0, 0.62, 1.0)
                + field(p + drift * 13.0 + vec2(time * 0.3, 9.0), 31.0, 0.5, 21.0) * 0.6
                + field(p + drift * 6.0 + vec2(time * 0.14, 3.0), 19.0, 0.36, 43.0) * 0.36;
            float veil = max(aurora.r, max(aurora.g, aurora.b));
            sky *= smoothstep(0.0, 0.14, above) * ease((intro - 0.15) / 1.6) * stars * (1.0 - min(veil * 1.3, 0.85));
            col += sky * vec3(0.84, 0.92, 1.0);
            col += meteor(p, size) * vec3(0.85, 0.95, 1.0) * stars * step(3.0, intro) * smoothstep(0.02, 0.2, above);
            vec3 air_ = low * exp(-d / 17.0) * 0.44 + mid * exp(-d / 58.0) * 0.27 + high * exp(-d / 165.0) * 0.17;
            col += air_ * (0.34 + 0.66 * heat) * lit * breath;
            col += aurora;
            col += mix(mid, low, 0.5) * wave * 0.13;
        } else {
            float deep = -d;
            col = vec3(0.011, 0.017, 0.031) + mid * 0.035 * air.a * exp(d / 220.0);
            // The aurora on the clouds below it.
            vec2 back = centre + away * (planet.z + deep * 1.7 + 6.0);
            vec3 seen = texture(haze, vec2(back.x / size.x, 1.0 - back.y / size.y)).rgb;
            col += seen * seen * (0.10 + 0.52 * air.a) * exp(d / 74.0);
            col += (low * exp(d / 9.0) * 0.40 + mid * exp(d / 46.0) * 0.13) * (0.3 + 0.7 * heat) * lit * breath;
            // Towns, crowded together the way towns are.
            // They lie on a ball, so they close up towards its edge.
            const float STREET = 5.0;
            float slope = reach / planet.z;
            float lean = max(sqrt(1.0 - slope * slope), 0.05);
            vec2 map = vec2(atan(rel.x, -rel.y), acos(slope)) * planet.z / STREET;
            map.x += time * 0.16;
            vec2 id = floor(map);
            float crowd = noise(id * 0.035 + 4.0) * 0.62 + noise(id * 0.11 + 9.0) * 0.38;
            crowd = smoothstep(0.55, 0.84, crowd) * (0.25 + 0.75 * noise(id * 0.37));
            if (hash(id + 0.5) < crowd) {
                vec2 spot = vec2(hash(id + 2.3), hash(id + 6.7)) * 0.8 + 0.1;
                vec2 off = (fract(map) - spot) * STREET * vec2(1.0, lean);
                float bright = hash(id + 9.1);
                float lamp = exp(-dot(off, off) / (0.35 + 0.5 * bright)) * (0.25 + bright * bright);
                float hum = 0.9 + 0.1 * sin(time * 1.3 + bright * 60.0);
                col += mix(vec3(1.0, 0.66, 0.34), vec3(1.0, 0.86, 0.66), bright) * lamp * hum * 0.62
                    * smoothstep(8.0, 60.0, deep) * exp(d / 190.0) * ease((intro - 0.9) / 1.4);
            }
        }
        float width = mix(0.65, 1.7, heat);
        float core = exp(-d * d / (width * width));
        vec3 hot = mix(low, vec3(0.96, 1.0, 1.0), 0.15 + 0.82 * heat);
        col += hot * core * lit * (0.55 + 0.65 * heat);
        col += low * ring * (exp(-abs(d) / 5.0) * 1.1 + exp(-abs(d) / 48.0) * 0.3);
    } else {
        // Sunrise seen along the limb. Work in fractions of the view so
        // the sun and its reflection stay together in the small preview.
        float unit = max(1.0, min(size.x, size.y * 1.45));
        float alt = d / unit;
        float east = (rel.x - size.x * 0.235 * (1.0 - sun)) / unit;
        float dawn = exp(-east * east * 9.0) * lit;
        float disc = length(vec2(east, alt - 0.002));
        float halo = exp(-disc * 8.0) * lit;
        vec3 amber = vec3(1.0, 0.68, 0.39);
        vec3 pearl = vec3(1.0, 0.97, 0.87);

        if (d > 0.0) {
            // Skylight grades through a cool lilac shadow into a long,
            // sunlit layer of ice. Keep a quiet reading area in the middle.
            float altitude = clamp(d / max(planet.y, 1.0), 0.0, 1.0);
            vec3 zenith = vec3(0.635, 0.780, 0.921);
            vec3 sky = mix(vec3(0.941, 0.938, 0.968), zenith, smoothstep(0.12, 1.12, altitude));
            sky = mix(sky, vec3(0.99, 0.872, 0.812), exp(-alt * 7.0) * (0.25 + 0.67 * dawn));
            col = mix(sky, vec3(1.0, 0.991, 0.963), air.a * 0.34);
            // The curtains have colour only at grazing angles. Their
            // motion is visible in the shade, fading into the sunlight.
            float strength = max(aurora.r, max(aurora.g, aurora.b));
            vec3 hue = aurora / max(strength, 0.001);
            float veil = (1.0 - exp(-strength * 2.8)) * (1.0 - dawn * 0.84);
            col = mix(col, hue * 0.57 + 0.35, veil * 0.68);
            vec3 twilight = mix(vec3(0.59, 0.72, 0.90), mid, 0.38 + 0.24 * veil);
            col = mix(col, twilight, exp(-alt * 32.0) * 0.77);
            col = mix(col, vec3(0.39, 0.61, 0.83), exp(-alt * 120.0) * 0.63);
            col = mix(col, amber, min(0.95, dawn * exp(-alt * 27.0) + halo * 0.55));
            col = mix(col, pearl, exp(-disc * 27.0) * lit);
            col += vec3(0.18, 0.16, 0.14) * exp(-disc * 16.0) * lit;
            float radius = 0.013;
            float edge = 0.65 / (scale * unit);
            col = mix(col, vec3(1.0), (1.0 - smoothstep(radius - edge, radius + edge, disc)) * lit);
            col = mix(col, low * 0.6 + 0.4, wave * 0.48);
        } else {
            // Project the wind onto a sphere. The sea catches a narrow track
            // of sunlight through the gaps between the cloud banks.
            float depth = sqrt(max(0.0, -d * (2.0 * planet.z + d)));
            vec2 map = vec2(atan(rel.x, -rel.y) * planet.z + time * 0.75, depth) / unit;
            float glint = exp(-east * east / (0.002 - 0.15 * alt) + alt * 6.0) * lit;
            vec3 sea = mix(vec3(0.055, 0.151, 0.292), vec3(0.15, 0.38, 0.58), 0.75 * dawn + 0.24 * noise(map * 15.0));
            sea = mix(sea, vec3(0.97, 0.71, 0.49), glint);

            // A diffuse shadow falls west of each bank. Model the relief
            // at the display resolution without a second weather pass.
            vec2 sunward = vec2(0.6 - east, 0.46) / size;
            float shadow = texture(haze, uv + sunward * 6.0).a;
            float slope = texture(haze, uv + sunward * 1.4).a - texture(haze, uv - sunward * 1.4).a;
            float rough = noise(map * 225.0) * 0.55 + noise(map * 511.0) * 0.3 + noise(map * 1080.0) * 0.15 - 0.5;
            float cover = smoothstep(0.14, 0.91, air.a + rough * 0.66);
            float light_ = clamp(air.a * 0.98 - 1.1 * slope + rough * 0.84, 0.0, 1.0);
            vec3 shade = mix(vec3(0.23, 0.35, 0.55), vec3(0.60, 0.48, 0.52), dawn);
            vec3 top = mix(vec3(0.82, 0.89, 0.99), vec3(1.0, 0.84, 0.66), dawn);
            vec3 cloud = mix(shade, top, light_);
            col = mix(sea * (1.0 - 0.52 * shadow), cloud, cover);
            vec3 airlight = mix(vec3(0.42, 0.64, 0.89), vec3(1.0, 0.71, 0.46), dawn);
            col = mix(col, airlight, 0.09 + 0.88 * exp(alt * 23.0));
            col += vec3(0.32, 0.25, 0.18) * exp(alt * 44.0 - east * east * 75.0) * lit;
        }
        // Thin bands of scattered light soften the limb. Avoid tracing an
        // even white outline around the whole globe.
        float band = abs(alt);
        col = mix(col, mix(vec3(0.70, 0.86, 1.0), pearl, dawn), exp(-band * 320.0) * 0.83);
        col += vec3(0.16, 0.12, 0.09) * exp(-band * 115.0 - east * east * 28.0) * lit;
        col = mix(col, low * 0.6 + 0.4, ring * exp(-abs(d) / 7.0));
    }

    // Sunrise, at the middle of the rim.
    if (sun > 0.0) {
        vec2 off = p - vec2(planet.x, planet.y - 3.0);
        float far = length(off);
        float open = d > 0.0 ? 1.0 : exp(d / 16.0);
        vec3 warm = light < 0.5 ? vec3(1.0, 0.80, 0.56) : vec3(1.0, 0.86, 0.66);
        float turn = atan(off.x, -off.y);
        float beams = pow(noise(vec2(turn * 8.0 + 20.0, time * 0.12)), 2.2) * exp(-far / 330.0) * 0.55;
        float glow = exp(-far / 20.0) * 1.3 + exp(-far / 105.0) * 0.55 + exp(-far / 380.0) * 0.24 + beams;
        float streak = exp(-abs(off.y) / 2.4) * exp(-abs(off.x) / 300.0) * 0.7;
        float amount = (glow * open + streak) * sun;
        if (light < 0.5) col += warm * amount;
        else col = mix(col, mix(vec3(1.0, 0.86, 0.62), vec3(1.0), min(amount * 0.8, 1.0)), min(amount * 1.5, 1.0) * 0.9);
    }
    return col;
}

// What the particles of the wave float in.
vec3 deep(vec2 p, vec2 size) {
    vec2 at = (p - vec2(0.80, 0.46) * size) / max(size.x, size.y);
    float r = length(at * vec2(1.0, 1.25));
    float on = ease(intro / 1.8);
    vec3 col;
    if (light < 0.5) {
        col = vec3(0.016, 0.024, 0.047);
        col += (low * 0.115 * exp(-r * r / 0.030) + high * 0.125 * bell((r - 0.34) / 0.19)) * on;
        vec2 drift = pointer.z * (pointer.xy - size * 0.5) / size;
        col += (field(p + drift * 10.0, 41.0, 0.4, 1.0) * 0.5 + field(p + drift * 5.0, 23.0, 0.3, 17.0) * 0.28)
            * stars * on * vec3(0.84, 0.92, 1.0);
    } else {
        float height = clamp(p.y / size.y, 0.0, 1.0);
        col = mix(vec3(0.982, 0.983, 0.99), vec3(0.876, 0.917, 0.963), height);
        // Keep the text side clear. Light follows the right-hand crest.
        col = mix(col, high, 0.19 * exp(-r * r / 0.075) * on);
        col = mix(col, vec3(1.0), 0.55 * exp(-dot(at, at) / 0.012) * on);
    }
    return col;
}

void main() {
    vec2 size = view.zw / scale;
    vec2 at = gl_FragCoord.xy - view.xy;
    vec2 p = vec2(at.x, view.w - at.y) / scale;
    vec3 col = kind == 0 ? horizon(p, size, at / view.zw) : deep(p, size);
    col = light < 0.5 ? shoulder(col) : min(col, 1.0);
    // Half a step of noise, or a sky this dark shows its bands.
    col += (hash(gl_FragCoord.xy * 0.7131) - 0.5) / 160.0;
    float inside = mask(p, size) * there;
    colour = vec4(clamp(col, 0.0, 1.0) * inside, inside);
}

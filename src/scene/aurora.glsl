// Horizon and Fjord share the same light, folds and palette.
uniform vec3 low;
uniform vec3 mid;
uniform vec3 high;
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

// One curtain. It is a ribbon seen from the side: where it folds back on
// itself there is more of it to look through, so it is brighter there.
vec3 curtain(float a, float h, float seed, float t, float rise, float height) {
    float w1 = a * 2.3 + t * 0.55 + seed;
    float w2 = a * 5.2 - t * 0.80 + seed * 2.3;
    float w3 = a * 11.0 + t * 1.10 + seed * 3.1;
    float s = a + 0.26 * sin(w1) + 0.115 * sin(w2) + 0.042 * sin(w3);
    float slope = 1.0 + 0.598 * cos(w1) + 0.598 * cos(w2) + 0.462 * cos(w3);
    float fold = 0.40 / (0.24 + abs(slope));
    float foot = 0.012 + 0.075 * noise(vec2(s * 2.6 + seed, t * 0.22));
    float tall = (0.22 + 0.62 * noise(vec2(s * 1.9 + seed * 5.0, t * 0.30))) * height * rise + 0.001;
    float y = (h - foot) / tall;
    if (y < -0.12) return vec3(0.0);
    float fine = noise(vec2(s * 52.0 + seed * 9.0, t * 0.9 + y * 0.35));
    float finer = noise(vec2(s * 128.0 - seed * 4.0, t * 1.4));
    float rays = 0.34 + 0.86 * fine * fine + 0.30 * finer;
    float body = smoothstep(-0.02, 0.045, y) * (0.72 * exp(-y * 3.4) + 0.34 * exp(-y * 1.25)) * (1.0 - smoothstep(0.7, 2.3, y));
    float line = (y - 0.03) / 0.035;
    float hem = exp(-line * line) * 0.42;
    float where_ = smoothstep(0.24, 0.72, noise(vec2(a * 1.25 + seed * 7.0, t * 0.17)));
    vec3 tint = mix(low, mid, smoothstep(0.10, 0.62, y));
    tint = mix(tint, high, smoothstep(0.42, 1.25, y));
    return tint * (body * rays + hem) * fold * where_;
}

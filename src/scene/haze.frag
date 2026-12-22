// The aurora, and in alpha the planet's clouds. Both are soft, so they are
// drawn small and stretched over the sky.
uniform vec2 size;
uniform float time;
uniform float intro;
uniform vec3 low;
uniform vec3 mid;
uniform vec3 high;
uniform vec3 planet;
uniform vec3 pointer;
in vec2 uv;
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

float clouds(vec2 p) {
    float sum = 0.0;
    float part = 0.5;
    mat2 turn = mat2(0.8, 0.6, -0.6, 0.8);
    for (int i = 0; i < 4; i++) {
        sum += part * noise(p);
        p = turn * p * 2.03;
        part *= 0.5;
    }
    return sum;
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
    float body = smoothstep(-0.02, 0.045, y) * (0.72 * exp(-y * 3.4) + 0.34 * exp(-y * 1.25)) * smoothstep(2.3, 0.7, y);
    float hem = exp(-pow((y - 0.03) / 0.035, 2.0)) * 0.42;
    float where_ = smoothstep(0.24, 0.72, noise(vec2(a * 1.25 + seed * 7.0, t * 0.17)));
    vec3 tint = mix(low, mid, smoothstep(0.10, 0.62, y));
    tint = mix(tint, high, smoothstep(0.42, 1.25, y));
    return tint * (body * rays + hem) * fold * where_;
}

void main() {
    vec2 p = vec2(uv.x, 1.0 - uv.y) * size;
    vec2 rel = p - vec2(planet.x, planet.y + planet.z);
    float d = length(rel) - planet.z;
    float along = atan(rel.x, -rel.y) * planet.z;
    float ref_ = max(planet.y, 240.0);
    vec3 sum = vec3(0.0);
    float t = time * 0.34;
    if (d > 0.0) {
        float a = along / 620.0;
        float h = d / ref_;
        float start = intro - 0.45 - abs(a) * 0.35;
        float rise = 1.0 - pow(1.0 - clamp(start / 2.0, 0.0, 1.0), 3.0);
        if (rise > 0.0) {
            sum += curtain(a, h, 1.7, t, rise, 1.0) * 0.95;
            sum += curtain(a * 1.25 + 0.6, h * 1.18, 4.9, t * 0.8, rise, 0.9) * 0.62;
            sum += curtain(a * 1.6 - 0.9, h * 1.4, 8.3, t * 0.65, rise, 0.85) * 0.40;
            // Quieter behind the clock, so the time stays easy to read.
            float x = (p.x - planet.x) / min(size.x * 0.5, 620.0);
            sum *= (1.0 - 0.60 * exp(-x * x * 5.0)) * rise;
            vec2 near = (p - pointer.xy) / 190.0;
            sum *= 1.0 + 0.85 * pointer.z * exp(-dot(near, near));
        }
    }
    float deep_ = max(-d, 0.0);
    float cover = clouds(vec2(along / 95.0 + time * 0.012, 26.0 * log(1.0 + deep_ / 40.0) / 9.0));
    cover = smoothstep(0.34, 0.78, cover);
    float grain = (hash(gl_FragCoord.xy) - 0.5) / 255.0;
    colour = vec4(sqrt(clamp(sum, 0.0, 1.0)) + grain, cover);
}

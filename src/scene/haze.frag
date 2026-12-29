// The aurora, and in alpha the planet's clouds. Both are soft, so they are
// drawn small and stretched over the sky.
uniform vec2 size;
uniform float time;
uniform float light;
uniform float intro;
uniform vec3 planet;
uniform vec3 pointer;
in vec2 uv;
out vec4 colour;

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
    float cover;
    if (light < 0.5) {
        float deep_ = max(-d, 0.0);
        cover = clouds(vec2(along / 95.0 + time * 0.012, 26.0 * log(1.0 + deep_ / 40.0) / 9.0));
        cover = smoothstep(0.34, 0.78, cover);
    } else if (d > 0.0) {
        // Wind shears a few long strands of cirrus high above the aurora.
        vec2 wind = vec2(p.x / 390.0 + time * 0.009, (p.y + 0.13 * p.x) / 49.0);
        wind.y += noise(wind * vec2(1.6, 0.31)) * 1.15;
        cover = smoothstep(0.46, 0.72, clouds(wind)) * smoothstep(0.32, 0.88, d / ref_);
    } else {
        // Project a weather system onto the sphere. The cloud banks narrow
        // towards the limb, with a second layer moving across their tops.
        float depth = sqrt(max(0.0, -d * (2.0 * planet.z + d)));
        vec2 map = vec2(along + time * 0.85, depth * 1.35) / 128.0;
        vec2 wind = vec2(noise(map * 0.68), noise(map * 0.63 + 13.2));
        float front = clouds(map + wind * 1.15);
        float wisps = clouds(map * 4.7 + vec2(time * 0.018, front * 3.0) + wind * 5.0);
        cover = smoothstep(0.38, 0.67, front * 0.67 + wisps * 0.45);
    }
    float grain = (hash(gl_FragCoord.xy) - 0.5) / 255.0;
    colour = vec4(sqrt(clamp(sum, 0.0, 1.0)) + grain, cover);
}

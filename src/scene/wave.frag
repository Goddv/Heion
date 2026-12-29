uniform vec4 view;
uniform float scale;
uniform vec4 corner;
uniform float light;
uniform int spacing;
uniform float intro;
in float sheen;
uniform vec3 low;
uniform vec3 mid;
uniform vec3 high;
uniform float there;
in float lift;
in float depth;
in float glow;
out vec4 colour;

float mask(vec2 p, vec2 size) {
    vec2 q = p - size * 0.5;
    float r = q.x < 0.0 ? (q.y < 0.0 ? corner.x : corner.w) : (q.y < 0.0 ? corner.y : corner.z);
    vec2 d = abs(q) - size * 0.5 + r;
    float edge = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
    return clamp(0.5 - edge * scale, 0.0, 1.0);
}

void main() {
    float a;
    if (spacing > 0) {
        a = (0.33 + 0.24 * sheen) * smoothstep(1.45, 1.95, intro);
    } else {
        vec2 uv = gl_PointCoord - vec2(0.5);
        float d = dot(uv, uv);
        if (d > 0.25) discard;
        a = max(0.0, exp(-d * mix(9.0, 18.0, depth)) - 0.02);
    }
    vec3 floor_ = light < 0.5 ? vec3(0.03, 0.07, 0.18) : mix(low, vec3(0.42, 0.52, 0.66), 0.45);
    vec3 peak = light < 0.5 ? vec3(1.0, 0.97, 0.94) : high * 0.55;
    vec3 col = mix(floor_, low, smoothstep(0.08, 0.38, lift));
    col = mix(col, mid, smoothstep(0.35, 0.62, lift));
    col = mix(col, high, smoothstep(0.58, 0.84, lift));
    col = mix(col, peak, smoothstep(0.80, 1.0, lift));
    col = mix(col, peak, clamp(glow * 0.65, 0.0, 0.85));
    a *= mix(0.80, 0.34, depth) * (0.62 + lift * 0.38 + glow * 0.4);
    vec2 at = gl_FragCoord.xy - view.xy;
    if (light > 0.5) {
        vec2 page = vec2(at.x / view.z, 1.0 - at.y / view.w);
        float open = smoothstep(0.48, 0.78, page.x);
        // Keep a calm margin under the date on the left.
        a *= mix(smoothstep(0.39, 0.59, page.y), 1.0, open) * 1.14;
        col = mix(col, vec3(0.97, 0.94, 0.89), sheen * 0.62);
    }
    a = clamp(a, 0.0, 1.0) * there * mask(vec2(at.x, view.w - at.y) / scale, view.zw / scale);
    // Light adds up in the dark; on a pale page the points are ink instead.
    colour = light < 0.5 ? vec4(col * a, 0.0) : vec4(col * 0.85 * a, a);
}

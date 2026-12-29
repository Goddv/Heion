// A sheet of points that rises like a range of hills to the right.
uniform mat4 camera;
uniform float scale;
uniform float grow;
uniform float time;
uniform float intro;
uniform vec3 touch;
uniform vec3 shock;
uniform ivec2 grid;
uniform int spacing;
uniform float light;
out float sheen;
out float lift;
out float depth;
out float glow;

float hash(float n) {
    vec2 p = fract(vec2(n * 0.1031, n * 0.1130));
    p += dot(p, p.yx + 33.33);
    return fract((p.x + p.y) * p.x);
}

void main() {
    // Selected rows also carry a continuous strand. Both passes sample
    // the same positions, even in a ripple or under the pointer.
    int row = spacing > 0 ? gl_InstanceID * spacing : gl_VertexID / grid.x;
    int column = gl_VertexID % grid.x;
    float id = float(row * grid.x + column);
    float u = float(column) / float(grid.x - 1);
    float v = float(row) / float(grid.y - 1);
    float x = (u - 0.5) * 36.0 + 2.0;
    float z = (v - 0.5) * 28.0 - 4.0;
    float right = smoothstep(0.05, 0.92, u);
    float tall = mix(0.25, 4.6, pow(right, 1.45));
    float t = time * 0.42;
    float y = sin(x * 0.28 - t * 1.1 + z * 0.14);
    y += cos(z * 0.36 + t * 0.85 - x * 0.12) * 0.55;
    y += sin((x + z) * 0.52 - t * 1.6) * 0.28;
    y = y * tall * 0.45 + pow(max(0.0, sin(x * 0.22 - t * 0.7 + 0.8)), 2.2) * 1.6 * right - 1.4;

    // Smaller waves refract the light as they travel across the main swell.
    float fold = x * 1.16 + z * 0.64 - t * 1.42 + sin(z * 0.47 + t);
    if (light > 0.5) {
        y += tall * (sin(fold) * 0.052 + sin(fold * 1.87 + t + z * 0.71) * 0.019);
    }
    sheen = pow(max(0.0, cos(fold - 0.5 * t)), 6.0);
    float seed = hash(id + 1.0);
    float turn = seed * 6.28318;
    float tilt = hash(id + 71.0) * 2.0 - 1.0;
    float far = 14.0 + 24.0 * hash(id + 143.0);
    float flat_ = sqrt(max(0.0, 1.0 - tilt * tilt));
    vec3 loose = vec3(far * flat_ * cos(turn) + 2.0, far * flat_ * sin(turn) + 2.0, far * tilt - 4.0);
    float settled = 1.0 - pow(1.0 - clamp(intro / 1.7, 0.0, 1.0), 3.2);
    vec3 pos = mix(loose, vec3(x, y, z), settled);

    vec2 from = pos.xz - touch.xy;
    // The sheet swells under the pointer, and parts a little.
    float near = exp(-dot(from, from) / 5.2) * touch.z * settled;
    pos.xz += normalize(from + vec2(0.0001)) * near * 0.34;
    pos.y += near * 0.72;
    float flash = 0.0;
    if (shock.z >= 0.0 && shock.z < 2.2) {
        float offset = (length(pos.xz - shock.xy) - shock.z * 12.0) * 0.85;
        float ring = exp(-offset * offset) * (1.0 - shock.z / 2.2);
        pos.y += ring * 1.1;
        flash = ring * 1.4;
    }
    gl_Position = camera * vec4(pos, 1.0);
    depth = clamp((gl_Position.w - 5.0) / 26.0, 0.0, 1.0);
    lift = clamp((y + 3.2) / 6.8, 0.0, 1.0);
    glow = clamp(near * 1.3 + flash, 0.0, 1.5);
    float dot_ = mix(17.0, 2.9, pow(depth, 0.72));
    if (light > 0.5) {
        // Leave air between the larger foreground points.
        dot_ *= (0.54 + 0.25 * depth + 0.18 * sheen) * (row % 5 == 0 ? 1.22 : 1.0);
    }
    gl_PointSize = max(1.0, dot_ * grow * scale * (0.72 + seed * 0.5) * (1.0 + glow * 0.35));
}

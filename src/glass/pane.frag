uniform sampler2D image;
uniform sampler2D haze;
uniform vec2 screen;
uniform vec4 area;
uniform vec4 tab;
uniform vec4 tint;
uniform vec4 feel;
uniform vec3 moon;
uniform float curve;
uniform float scale;
uniform float lift;

out vec4 color;

float noise(vec2 at) {
    return fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715))));
}

float slab(vec2 at, vec4 area, float bend) {
    vec2 far = abs(at - (area.xy + area.zw) * 0.5) - (area.zw - area.xy) * 0.5 + bend;
    vec2 out_there = max(far, 0.0);
    float corner = pow(pow(out_there.x, 2.4) + pow(out_there.y, 2.4), 1.0 / 2.4);
    return corner + min(max(far.x, far.y), 0.0) - bend;
}

float fuse(float a, float b, float reach) {
    float mixed = max(reach - abs(a - b), 0.0) / max(reach, 0.001);
    return min(a, b) - mixed * mixed * reach * 0.25;
}

float shape(vec2 at) {
    float page = slab(at, area, curve);
    if (tab.z <= tab.x) {
        return page;
    }
    float room = at.x < (tab.x + tab.z) * 0.5 ? tab.x - area.x : area.z - tab.z;
    return fuse(page, slab(at, tab, 9.0 * scale), clamp(room - 4.0 * scale, 0.0, 11.0 * scale));
}

vec3 behind(vec2 at, float frost) {
    return mix(texture(image, at / screen).rgb, texture(haze, at / screen).rgb, frost);
}

void main() {
    vec2 at = gl_FragCoord.xy;
    float depth = shape(at);
    float inside = clamp(0.5 - depth, 0.0, 1.0);
    float shadow = lift * exp(-max(depth, 0.0) / (9.0 * scale)) * 0.8;
    if (inside <= 0.0) {
        color = vec4(0.0, 0.0, 0.0, shadow);
        return;
    }
    vec2 slope = vec2(shape(at + vec2(1.0, 0.0)) - shape(at - vec2(1.0, 0.0)), shape(at + vec2(0.0, 1.0)) - shape(at - vec2(0.0, 1.0)));
    vec2 outward = slope / max(length(slope), 0.0001);
    float rise = clamp(1.0 + depth / (13.0 * scale), 0.0, 1.0);
    float lens = rise * rise * rise * feel.y * scale;
    float frost = min(feel.x * (1.0 - 0.20 * rise * rise), 1.0);
    vec3 light;
    light.r = behind(at - outward * lens * 0.93, frost).r;
    light.g = behind(at - outward * lens, frost).g;
    light.b = behind(at - outward * lens * 1.07, frost).b;
    float peak = max(light.r, max(light.g, light.b));
    light *= vec3(1.08, 1.24, 1.54) / (1.0 + 3.4 * peak);
    light = mix(light, tint.rgb, tint.a);

    vec2 path = moon.xy - at;
    float far = length(path) / scale;
    vec2 toward = path / max(length(path), 0.0001);
    float facing = dot(outward, toward);
    float lit = pow(max(facing, 0.0), 1.6) * exp(-far / 210.0) * 1.15;
    lit += pow(max(-facing, 0.0), 2.4) * exp(-far / 330.0) * 0.42;
    float width = max(scale, 1.0);
    float rim = clamp(1.0 - abs(depth + width * 0.5) / width, 0.0, 1.0);
    vec3 beam = vec3(0.80, 0.88, 1.0);
    light += beam * rim * (lit + 0.13) * feel.z;
    light += beam * rise * rise * lit * 0.13 * feel.z;
    light += vec3(0.42, 0.56, 0.92) * exp(-far / 130.0) * 0.075;
    light += beam * feel.w * (0.55 + 0.9 * (at.y - area.y) / (area.w - area.y));
    light += (noise(at) - 0.5) / 128.0;
    color = vec4(max(light, 0.0), 1.0) * inside + vec4(0.0, 0.0, 0.0, shadow) * (1.0 - inside);
}

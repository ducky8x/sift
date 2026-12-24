uniform vec3 moon;
uniform float scale;
uniform float glow;
uniform float part;
uniform float curve;
uniform vec4 box;

out vec4 color;

const int DARK[10] = int[10](0, 48, 56, 280, 768, 0, 6, 71, 34, 0);
const int DIM[10] = int[10](32, 76, 68, 740, 128, 774, 9, 152, 325, 16);

float noise(vec2 at) {
    return fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715))));
}

float slab(vec2 at, vec4 area, float bend) {
    vec2 far = abs(at - (area.xy + area.zw) * 0.5) - (area.zw - area.xy) * 0.5 + bend;
    return length(max(far, 0.0)) + min(max(far.x, far.y), 0.0) - bend;
}

vec4 night(vec2 at) {
    float far = length(at - moon.xy) / scale;
    vec3 light = vec3(0.120, 0.175, 0.360) * exp(-far * far / 21000.0) * (0.72 + 0.38 * glow);
    light += vec3(0.026, 0.040, 0.105) * exp(-far / 180.0) * (0.85 + 0.35 * glow);
    return vec4(max(light + (noise(at) - 0.5) / 160.0, 0.0), 1.0);
}

vec4 disc(vec2 at) {
    const float lean = 0.24;
    mat2 turn = mat2(cos(lean), sin(lean), -sin(lean), cos(lean));
    vec2 place = turn * (at - moon.xy) / moon.z;
    float cover = clamp((1.0 - max(abs(place.x), abs(place.y))) * moon.z + 0.5, 0.0, 1.0);
    ivec2 cell = ivec2(clamp(floor((place * 0.5 + 0.5) * 10.0), 0.0, 9.0));
    float shade = 0.97;
    shade -= ((DIM[cell.y] >> cell.x) & 1) == 1 ? 0.13 : 0.0;
    shade -= ((DARK[cell.y] >> cell.x) & 1) == 1 ? 0.27 : 0.0;
    shade *= 0.90 + 0.10 * place.y;
    return vec4(mix(vec3(0.20, 0.28, 0.46), vec3(0.92, 0.95, 1.0), shade), 1.0) * cover;
}

void main() {
    vec2 at = gl_FragCoord.xy;
    if (part < 0.5) {
        color = night(at);
    } else if (part < 1.5) {
        color = disc(at);
    } else {
        color = vec4(clamp(0.5 - slab(at, box, curve), 0.0, 1.0));
    }
}

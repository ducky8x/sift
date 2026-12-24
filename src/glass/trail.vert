in vec2 polar;
in vec2 path;
in vec2 grain;
in float push;

uniform vec2 screen;
uniform vec3 moon;
uniform float focal;
uniform float sweep;

out vec2 across;
out float half_width;
out float bright;

void main() {
    half_width = max(grain.x * focal, 0.6);
    float reach = half_width + 1.0;
    float angle = polar.y + sweep * path.x;
    vec2 outward = vec2(cos(angle), sin(angle));
    vec2 onward = vec2(-outward.y, outward.x);
    vec2 at = moon.xy + outward * (polar.x * focal + path.y * reach) + onward * push * reach;
    across = vec2(path.y, push) * reach;
    bright = grain.y * (push == 0.0 ? 0.62 * path.x * path.x * smoothstep(0.0, 0.05, sweep) : 1.0);
    gl_Position = vec4(at / screen * 2.0 - 1.0, 0.0, 1.0);
}

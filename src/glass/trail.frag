in vec2 across;
in float half_width;
in float bright;

out vec4 color;

void main() {
    vec2 cover = clamp(half_width + 0.5 - abs(across), 0.0, 1.0);
    color = vec4(vec3(0.80, 0.87, 1.0) * bright * cover.x * cover.y, 0.0);
}

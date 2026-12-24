uniform vec4 box;
uniform vec2 screen;

void main() {
    vec2 spot = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    gl_Position = vec4(mix(box.xy, box.zw, spot) / screen * 2.0 - 1.0, 0.0, 1.0);
}

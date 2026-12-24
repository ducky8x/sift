uniform sampler2D image;
uniform vec2 screen;
uniform vec2 texel;

out vec4 color;

void main() {
    vec2 at = gl_FragCoord.xy / screen;
    vec2 side = vec2(texel.x, 0.0);
    vec2 rise = vec2(0.0, texel.y);
    vec4 sum = texture(image, at + side * 2.0) + texture(image, at - side * 2.0);
    sum += texture(image, at + rise * 2.0) + texture(image, at - rise * 2.0);
    sum += 2.0 * (texture(image, at + side + rise) + texture(image, at - side - rise));
    sum += 2.0 * (texture(image, at + side - rise) + texture(image, at - side + rise));
    color = sum / 12.0;
}

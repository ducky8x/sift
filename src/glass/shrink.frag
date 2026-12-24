uniform sampler2D image;
uniform vec2 screen;
uniform vec2 texel;

out vec4 color;

void main() {
    vec2 at = gl_FragCoord.xy / screen;
    vec4 sum = texture(image, at) * 4.0;
    sum += texture(image, at + texel) + texture(image, at - texel);
    sum += texture(image, at + vec2(texel.x, -texel.y)) + texture(image, at + vec2(-texel.x, texel.y));
    color = sum / 8.0;
}

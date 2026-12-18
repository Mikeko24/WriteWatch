#version 330 core
uniform sampler2D previous, currentView;
uniform float progress, sigma;
uniform int vertical;
out vec4 color;

void main() {
    vec2 size = vec2(textureSize(currentView, 0));
    vec2 uv = gl_FragCoord.xy / size;
    // CSS circle percentages use the normalized diagonal. GL starts at bottom left.
    float radius = 1.5 * progress * length(size) / sqrt(2.0);
    float distanceToEdge = radius - length(gl_FragCoord.xy - vec2(size.x * 0.5, 0.0));
    if (vertical == 1 && distanceToEdge < -0.5) {
        color = texture(previous, uv);
        return;
    }
    vec2 axis = (vertical == 1 ? vec2(0,1) : vec2(1,0)) / size;
    vec4 sum = texture(currentView, uv);
    float total = 1.0;
    // Pair neighboring Gaussian taps using linear texture filtering.
    for (int i = 1; i <= int(ceil(3.0 * sigma)); i += 2) {
        vec2 d = vec2(i, i+1);
        vec2 w = exp(-0.5 * d * d / (sigma * sigma));
        float weight = w.x + w.y;
        if (weight < 0.00001) break;
        vec2 delta = axis * (dot(d,w) / weight);
        sum += weight * (texture(currentView, uv-delta) + texture(currentView, uv+delta));
        total += 2.0 * weight;
    }
    color = sum / total;
    if (vertical == 1)
        color = mix(texture(previous, uv), color, clamp(distanceToEdge + 0.5, 0.0, 1.0));
}

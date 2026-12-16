shader_type canvas_item;
// Painted shore and hull stay solid. Only the reflected sky drifts.
void fragment() {
    vec2 map_size = 0.25 / TEXTURE_PIXEL_SIZE;
    vec2 p = UV * map_size;
    vec2 hull = vec2(p.x - (858.0 + (p.y - 355.0) * 0.22), p.y-355.0);
    float water = smoothstep(833.0, 849.0, p.x) * smoothstep(69.0, 115.0, p.y);
    water *= smoothstep(1.0, 1.35, length(hull / vec2(19.0, 65.0)));
    float wave = sin(p.y * 0.63 + sin(p.x * 0.12 - TIME * 0.78) + TIME * 1.7);
    vec2 drift = water * vec2(wave * 1.25, sin(p.y * 0.24 + TIME * 0.72) * 0.65);
    vec4 paint = texture(TEXTURE, UV + drift / map_size);
    float sparkle = smoothstep(0.91, 1.0, wave * sin(p.x * 0.19 + p.y * 0.3 - TIME));
    paint.rgb += water * sparkle * vec3(0.19, 0.16, 0.10);
    COLOR = paint;
}

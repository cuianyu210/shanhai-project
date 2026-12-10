shader_type canvas_item;
render_mode unshaded;

uniform sampler2D screen_texture : hint_screen_texture, repeat_disable, filter_linear;
uniform vec2 blur_center = vec2(0.5, 0.5);
uniform float blur_power : hint_range(0.0, 0.05, 0.001) = 0.005;
uniform int sampling_count : hint_range(2, 32, 1) = 12;

void fragment() {
	vec2 direction = SCREEN_UV - blur_center;
	vec4 accumulated = vec4(0.0);
	int count = clamp(sampling_count, 2, 32);
	for (int i = 0; i < count; i++) {
		float offset = float(i) / float(count - 1);
		vec2 sample_uv = clamp(SCREEN_UV - direction * blur_power * offset, vec2(0.0), vec2(1.0));
		accumulated += textureLod(screen_texture, sample_uv, 0.0);
	}
	COLOR = accumulated / float(count);
}

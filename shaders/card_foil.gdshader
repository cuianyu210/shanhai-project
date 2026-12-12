shader_type canvas_item;
uniform bool rainbow = false;
uniform float intensity : hint_range(0.0,1.0) = 0.32;
float hash(vec2 p) { return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
void fragment() {
    vec4 base=texture(TEXTURE,UV);
    vec2 cell=floor(UV*vec2(44.0,60.0));
    float flake=step(0.79,hash(cell));
    float sweep=pow(max(0.0,1.0-abs(fract(UV.x*0.55+UV.y*0.35-TIME*0.12)-0.5)*5.0),3.0);
    vec3 foil=rainbow ? 0.5+0.5*cos(vec3(0.0,2.1,4.2)+UV.y*8.0+TIME) : vec3(1.0,0.72,0.25);
    float edge=smoothstep(0.0,0.045,UV.x)*smoothstep(0.0,0.045,1.0-UV.x);
    COLOR=vec4(base.rgb+foil*sweep*(0.18+flake*0.82)*intensity*edge,base.a);
}

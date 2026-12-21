// Same tinted atlas, mask and scene fog as StandardMaterial's unlit path.
// This path never builds a PbrInput or evaluates surface lighting.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view},
};
@if(DISTANCE_FOG)
import bevy_pbr::render::{
    mesh_view_bindings::fog,
    pbr_functions::apply_fog,
};
@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};
@if(TONEMAP_IN_SHADER && DEBAND_DITHER)
import bevy_render::maths::powsafe;

@group(3) @binding(0) var<uniform> tint: vec4<f32>;
@group(3) @binding(1) var atlas: texture_2d<f32>;
@group(3) @binding(2) var atlas_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let texel = textureSampleBias(atlas, atlas_sampler, in.uv, view.mip_bias);
    if texel.a < 0.42 {
        discard;
    }
    var color = vec4<f32>((in.color.rgb * tint.rgb) * texel.rgb, 1.0);
    @if(DISTANCE_FOG)
    color = apply_fog(fog, color, in.world_position.xyz, view.world_position.xyz, in.position.xy);
    @if(TONEMAP_IN_SHADER) {
        color = tone_mapping(color, view.color_grading);
        @if(DEBAND_DITHER) {
            let srgb = powsafe(color.rgb, 1.0 / 2.2) + screen_space_dither(in.position.xy);
            color = vec4<f32>(powsafe(srgb, 2.2), color.a);
        }
    }
    var out: FragmentOutput;
    out.color = color;
    return out;
}

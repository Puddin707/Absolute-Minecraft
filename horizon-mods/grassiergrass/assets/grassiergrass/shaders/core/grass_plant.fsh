#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:dynamictransforms.glsl>
#include <minecraft:globals.glsl>
#include <minecraft:fog.glsl>

// Must match the std140 layout written by GrassShaderUniforms.write.
layout(std140) uniform GrassInfo {
    vec4 WindParams;
    vec4 WindParams2;       // xy = noise scroll offset, z = noise scale, w = blade width multiplier
    vec4 StyleParams;       // w = grass brightness
    vec4 GradientParams;
    vec4 TrailParams2;
    vec4 EntityPushers[8];
};

uniform sampler2D Sampler0; // block atlas (the plant's own sprite)

layout(location = 0) in float sphericalVertexDistance;
layout(location = 1) in float cylindricalVertexDistance;
layout(location = 2) in vec4 vertexColor;
layout(location = 3) in vec2 texCoord0;

layout(location = 0) out vec4 fragColor;

void main() {
    // Plant mode: keep the real sprite as-is. Brightness is deliberately NOT driven by the
    // scrolling noise -- a whole plant shares one noiseCoord, so the wave flashed the entire
    // sprite in and out instead of rippling across it. The Iris compute path shades plants the
    // same way (flat sprite colour * brightness); keep the two paths in step.
    vec4 color = texture(Sampler0, texCoord0) * vertexColor * ColorModulator;
    if (color.a < 0.1) {
        discard;
    }
    color.rgb = clamp(color.rgb * StyleParams.w, 0.0, 1.0); // user grass brightness
    fragColor = apply_fog(color, sphericalVertexDistance, cylindricalVertexDistance,
        FogEnvironmentalStart, FogEnvironmentalEnd, FogRenderDistanceStart, FogRenderDistanceEnd, FogColor);
}

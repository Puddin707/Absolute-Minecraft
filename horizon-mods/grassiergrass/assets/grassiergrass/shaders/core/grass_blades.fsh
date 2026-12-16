#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:dynamictransforms.glsl>
#include <minecraft:globals.glsl>
#include <minecraft:fog.glsl>

// Must match the std140 layout written by GrassShaderUniforms.write (and grass_blades.vsh).
// This fragment shader does not animate geometry. It only shades the blade shape using the stable
// per-blade coordinates and the vertex shader's local wind magnitude.
layout(std140) uniform GrassInfo {
    vec4 WindParams;
    vec4 WindParams2;
    vec4 StyleParams;       // x = styleVanilla, w = grass brightness
    vec4 GradientParams;    // x = base multiplier, y = tip multiplier, z = curve
    vec4 TrailParams2;
    vec4 EntityPushers[8];
};

// Blade shape for the active style, swapped by GrassDrawDispatcher (see GrassRenderType.shapeTexture).
uniform sampler2D Sampler0;

layout(location = 0) in float sphericalVertexDistance;
layout(location = 1) in float cylindricalVertexDistance;
layout(location = 2) in vec4 vertexColor;
// x = width across the blade; y = the baked snow blend (height rides in bladeHeight, not V).
layout(location = 3) in vec2 texCoord0;

// flat: exactly constant per blade so the variant-column hash can't pick up interpolation wobble.
layout(location = 4) flat in vec2 noiseCoord;

layout(location = 5) in float bladeHeight;

// Scrolling-noise brightness wave, sampled and shaped once per blade in the vertex shader.
layout(location = 8) flat in float colorWave;

// Number of brightness bands for this blade, scaled to its final length in the vertex shader.
layout(location = 7) flat in float segmentCount;

layout(location = 0) out vec4 fragColor;

const float WAVE_DARK_MULTIPLIER = 0.85;
const float WAVE_BRIGHT_MULTIPLIER = 1.0;
const float TAPERED_GRADIENT_BASE_SCALE = 0.75;

const float SEGMENT_MAX_COUNT = 4.0;      // must match grass_blades.vsh AND the stripe count in grass_bands.png
const float SEGMENT_BAND_VARIANTS = 8.0;  // must match the column count in grass_bands.png

float bladeGradient(float height, float bottomMultiplier) {
    float shaped = pow(clamp(height, 0.0, 1.0), max(GradientParams.z, 0.001));
    return mix(GradientParams.x * bottomMultiplier, GradientParams.y, shaped);
}

void main() {
    vec4 color = vertexColor * ColorModulator;

    // Defensive clamps. The vertex shader should already emit 0..1 values, but this prevents
    // accidental mix() extrapolation if future shader changes push a value out of range.
    float height = clamp(bladeHeight, 0.0, 1.0);
    float wind = clamp(colorWave, 0.0, 1.0);
    float snowAmount = clamp(texCoord0.y, 0.0, 1.0);

    // Style is just a swapped shape texture (both draw the same constant-width strip):
    //  - SEGMENTED: a stripe texture, rgb = equal-brightness bands, alpha opaque. Height-aware V
    //    samples fewer stripes on short blades (segmentCount is world-length scaled), so band pitch
    //    stays ~constant instead of squishing. Clamp inside the top texel so the tip doesn't wrap
    //    to the base.
    //  - TAPERED: a silhouette texture, alpha carves the taper, rgb white.
    // Everything below (gradient, wind shimmer, cutout) is shared.
    vec4 shape;
    float gradientBase;
    if (StyleParams.x > 0.5) {
        float bandV = min(height * segmentCount / SEGMENT_MAX_COUNT, 0.999);
        // Pick a per-blade variant column (stable per blade via world-locked noiseCoord) so
        // neighbouring segmented blades don't all show the identical band pattern.
        float variant = fract(sin(dot(noiseCoord, vec2(12.9898, 78.233))) * 43758.5453);
        float bandU = (floor(variant * SEGMENT_BAND_VARIANTS) + 0.5) / SEGMENT_BAND_VARIANTS;
        shape = texture(Sampler0, vec2(bandU, bandV));
        gradientBase = 1.0;
    } else {
        shape = texture(Sampler0, vec2(texCoord0.x, 1.0 - height));
        gradientBase = TAPERED_GRADIENT_BASE_SCALE;
    }

    color.a *= shape.a;
    if (color.a < 0.1) {
        discard;
    }

    float gradient = bladeGradient(height, gradientBase);
    float waveMultiplier = mix(WAVE_DARK_MULTIPLIER, WAVE_BRIGHT_MULTIPLIER, wind);
    // Snow-covered stretches keep the baked white tint instead of the decorative band/gradient
    // shading, which would otherwise darken the snow.
    vec3 decorativeMultiplier = shape.rgb * gradient * waveMultiplier;
    color.rgb *= mix(decorativeMultiplier, vec3(1.0), snowAmount);

    color.rgb = clamp(color.rgb * StyleParams.w, 0.0, 1.0); // user grass brightness

    fragColor = apply_fog(
        color,
        sphericalVertexDistance,
        cylindricalVertexDistance,
        FogEnvironmentalStart,
        FogEnvironmentalEnd,
        FogRenderDistanceStart,
        FogRenderDistanceEnd,
        FogColor
    );
}

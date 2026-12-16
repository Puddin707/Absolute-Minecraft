#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:dynamictransforms.glsl>
#include <minecraft:projection.glsl>
#include <minecraft:globals.glsl>
#include <minecraft:fog.glsl>
#include <minecraft:sample_lightmap.glsl>

// Per-frame animation knobs, shared with the blade shader (std140, must match GrassShaderUniforms).
layout(std140) uniform GrassInfo {
    vec4 WindParams;        // xy = wind direction, z = flutter phase, w = plant bob phase
    vec4 WindParams2;       // xy = noise scroll offset, z = noise scale, w = blade width multiplier
    vec4 StyleParams;       // x = styleVanilla, y = wind intensity, z = unused
    vec4 GradientParams;
    vec4 TrailParams2;      // xy = trail-field origin reduced mod NOISE_TILE, zw = reserved
    vec4 EntityPushers[8];
};

layout(location = 0) in vec3 Position;
layout(location = 1) in vec4 Color;
layout(location = 2) in vec2 UV0;
layout(location = 3) in ivec2 UV2;
layout(location = 4) in vec3 Normal;

uniform sampler2D Sampler2; // lightmap
uniform sampler2D Sampler3; // wind-field noise
uniform sampler2D Sampler4; // entity interaction trail field

layout(location = 0) out float sphericalVertexDistance;
layout(location = 1) out float cylindricalVertexDistance;
layout(location = 2) out vec4 vertexColor;
layout(location = 3) out vec2 texCoord0;
layout(location = 4) flat out vec2 noiseCoord;

// Plants sway GENTLER than grass: a small head lean + a slow cross-wind head bob, both
// scaled by height^2 so the root stays planted. Tunable.
const float PLANT_SWAY_STRENGTH = 0.32;
const float PLANT_SWAY_BASE_LEAN = 0.4;
const float PLANT_SWAY_GUST_RANGE = 0.8;
const float PLANT_BOB_STRENGTH = 0.06;
const float PLANT_IDLE_BOB_STRENGTH = 0.14; // speed 0: upright plants still drift a little
const float WIND_FIELD_SCALE = 0.5;
const float TRAIL_WIND_SUPPRESSION = 0.95;
// World size of the noise tile baked into noiseCoord (GrassGeometry.NOISE_WORLD_TILE_BLOCKS).
const float NOISE_TILE = 32.0;
// How far the trail leans a plant. height^2-weighted so the base stays planted and the head
// (incl. the upper half of a two-block plant, fraction 0.5->1) bends away from the player.
const float PLANT_TRAIL_PUSH = 1.2;

float sampleSmoothNoise(vec2 uv) {
    vec2 textureSizePixels = vec2(textureSize(Sampler3, 0));
    vec2 pixel = fract(uv) * textureSizePixels - 0.5;
    vec2 pixelFloor = floor(pixel);
    vec2 blend = smoothstep(vec2(0.0), vec2(1.0), fract(pixel));
    vec2 baseUv = (pixelFloor + 0.5) / textureSizePixels;
    vec2 pixelStep = 1.0 / textureSizePixels;

    float bottomLeft = texture(Sampler3, baseUv).r;
    float bottomRight = texture(Sampler3, baseUv + vec2(pixelStep.x, 0.0)).r;
    float topLeft = texture(Sampler3, baseUv + vec2(0.0, pixelStep.y)).r;
    float topRight = texture(Sampler3, baseUv + pixelStep).r;
    float bottom = mix(bottomLeft, bottomRight, blend.x);
    float top = mix(topLeft, topRight, blend.x);
    return mix(bottom, top, blend.y);
}

void main() {
    float windStrength = StyleParams.y;
    float bobStrength = max(windStrength, PLANT_IDLE_BOB_STRENGTH);
    vec2 windDirRaw = WindParams.xy;
    vec2 windDir = length(windDirRaw) > 0.001 ? normalize(windDirRaw) : vec2(1.0, 0.0);

    vec3 pos = Position + ModelOffset;
    float height = clamp(Normal.z, 0.0, 1.0);
    noiseCoord = Normal.xy * 0.5 + 0.5;

    // Sample trails before applying wind so affected plants can let the entity push own the pose.
    vec4 trailParams = EntityPushers[0];

    // Sample the trail once per plant, at the block CENTER -- never per vertex. The two crossed
    // sprites' corners sit at different XZ, so sampling each independently gives them different
    // trail directions/strengths and shears them apart. noiseCoord = frac(worldCenter / NOISE_TILE)
    // is shared by every vertex of the plant, so recover the block center in trail-field space from
    // it and pick the representative nearest this vertex (always the plant's own centre, <1 block
    // away). Also covers 2-block plants: both halves share one centreline across the seam.
    vec2 vertexTrail = pos.xz - trailParams.xy;
    vec2 centerMod = mod(NOISE_TILE * noiseCoord - TrailParams2.xy, NOISE_TILE);
    vec2 plantCenter = vertexTrail
            + mod(centerMod - vertexTrail + 0.5 * NOISE_TILE, NOISE_TILE) - 0.5 * NOISE_TILE;

    // Skip the field fetch entirely when the trail system is inactive (strength 0). trailParams.w is
    // a uniform, so this branch is coherent across the draw. Defaults leave every term unchanged.
    vec2 trailDir = windDir;
    float trailStrength = 0.0;
    float trailWindMultiplier = 1.0;
    if (trailParams.w > 0.0) {
        vec2 trailUv = plantCenter * trailParams.z;
        vec2 trailInside = step(vec2(0.0), trailUv) * step(trailUv, vec2(1.0));
        vec4 trailSample = texture(Sampler4, trailUv);
        vec2 sampledDir = trailSample.rg * 2.0 - 1.0;
        float sampledDirLength = length(sampledDir);
        trailDir = sampledDirLength > 0.001 ? sampledDir / sampledDirLength : windDir;
        trailStrength = trailSample.b * trailInside.x * trailInside.y * trailParams.w;
        float trailEffect = clamp(trailStrength, 0.0, 1.0);
        trailWindMultiplier = 1.0 - trailEffect * TRAIL_WIND_SUPPRESSION;
    }

    // Scrolling gust field: organic, world-locked, advanced by Java as an accumulated offset.
    vec2 windFieldUv = noiseCoord * WIND_FIELD_SCALE + WindParams2.xy;
    float windField = sampleSmoothNoise(windFieldUv);

    // Whole-plant head lean into the wind, pulsing with gusts; base planted (height^2).
    float lean = PLANT_SWAY_BASE_LEAN + windField * PLANT_SWAY_GUST_RANGE;
    float sway = lean * windStrength * trailWindMultiplier * height * height * PLANT_SWAY_STRENGTH;
    pos.xz += windDir * sway;

    // Gentle cross-wind head bob, per-plant phase so neighbours aren't in lockstep.
    vec2 crossWindDir = vec2(-windDir.y, windDir.x);
    float phase = dot(noiseCoord, vec2(97.0, 151.0));
    float bob = sin(WindParams.w + phase) * PLANT_BOB_STRENGTH * height * height;
    pos.xz += crossWindDir * (bob * bobStrength * trailWindMultiplier);

    pos.xz += trailDir * (trailStrength * height * height * PLANT_TRAIL_PUSH);

    gl_Position = ProjMat * ModelViewMat * vec4(pos, 1.0);

    sphericalVertexDistance = fog_spherical_distance(pos);
    cylindricalVertexDistance = fog_cylindrical_distance(pos);
    vertexColor = vec4(Color.rgb, 1.0) * sample_lightmap(Sampler2, UV2);
    texCoord0 = UV0;
}

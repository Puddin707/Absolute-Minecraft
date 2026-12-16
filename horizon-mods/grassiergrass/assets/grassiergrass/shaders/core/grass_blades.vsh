#version 330
#extension GL_ARB_separate_shader_objects : require

#define USE_HARDWARE_LINEAR_NOISE 0

#include <minecraft:dynamictransforms.glsl>
#include <minecraft:projection.glsl>
#include <minecraft:globals.glsl>
#include <minecraft:fog.glsl>
#include <minecraft:sample_lightmap.glsl>

// Per-frame animation knobs, packed by GrassShaderUniforms.write.
// std140 layout must match Java exactly.
layout(std140) uniform GrassInfo {
    vec4 WindParams;        // xy = wind direction, z = flutter phase, w = plant bob phase
    vec4 WindParams2;       // xy = noise scroll offset, z = noise scale, w = blade width multiplier
    vec4 StyleParams;       // x = segmented style, y = wind intensity, z = blade visual height, w = brightness
    vec4 GradientParams;    // x = base multiplier, y = tip multiplier, z = curve
    vec4 TrailParams2;      // xy = trail-field origin reduced mod NOISE_TILE, zw = reserved
    vec4 EntityPushers[8];  // interaction trail params + reserved slots
};

layout(location = 0) in vec3 Position;
layout(location = 1) in vec4 Color;
layout(location = 2) in vec2 UV0;
layout(location = 3) in ivec2 UV2;
layout(location = 4) in vec3 Normal;

uniform sampler2D Sampler2; // lightmap
uniform sampler2D Sampler3; // animation/color noise
uniform sampler2D Sampler4; // entity interaction trail field

layout(location = 0) out float sphericalVertexDistance;
layout(location = 1) out float cylindricalVertexDistance;
layout(location = 2) out vec4 vertexColor;
layout(location = 3) out vec2 texCoord0;
layout(location = 4) flat out vec2 noiseCoord;
layout(location = 5) out float bladeHeight;
layout(location = 6) flat out float windForceMagnitude;
layout(location = 7) flat out float segmentCount;
// Brightness shimmer: the scrolling noise, shaped, sampled once per blade here (noiseCoord is flat)
// so the fragment shader needs no texture fetch. Reuses the windNoise fetch below. This is the raw
// field, deliberately not windForceMagnitude: the wave must scroll at full contrast even in calm
// wind, whereas the lean force is gated by wind speed and capped by LEAN_RESPONSE_MAX.
layout(location = 8) flat out float colorWave;

// Animation model overview:
// 1. CPU bakes a straight blade as stacked quads and packs blade identity into Color.a/Normal.
// 2. The shader recovers the baked blade centerline.
// 3. Regional height/width noise adjusts the final rendered blade shape.
// 4. Stable per-blade height variation breaks up block-uniform blade height.
// 5. Main wind rotates the tip down and forward.
// 6. Wind curve adds a bell-shaped extra bow near medium lean.
// 7. Entity trails add temporary local lean sampled from a world-locked texture.
// 8. Rest curve gives calm grass a random posture.
// 9. Tip flutter adds a high-frequency cross-lean offset near the upper blade.
// 10. Final width is restored around the curved spine, with a subtle camera-facing turn.

const float PI2 = 6.2831853;

const float MAX_WIND_INTENSITY = 5.0;
const float MAX_ROTATION_RADIANS = 1.05;

// Scrolling-noise brightness wave shaping.
const float COLOR_WAVE_CONTRAST = 1.0;
const float COLOR_WAVE_BIAS = 0.5;
const float COLOR_WAVE_SOFTNESS = 0.0;

const float BEND_MIN_HEIGHT_NOISE = 0.0;
const float BEND_FULL_HEIGHT_NOISE = 0.1;
const float BEND_AMOUNT = 0.1;
const float BEND_LOWER_CONTROL_HEIGHT = 0.45;
const float BEND_UPPER_CONTROL_HEIGHT = 0.82;
const float BEND_LOWER_CONTROL_FRACTION = 0.0;
const float BEND_UPPER_CONTROL_FRACTION = 0.22;
const float BEND_TIP_FRACTION = 1.0;

const float WIND_CURVE_ROTATION = 0.4;
const float WIND_CURVE_PEAK_ROTATION = 0.52;
const float WIND_CURVE_LOWER_ROTATION_FRACTION = 0.30;
const float WIND_CURVE_UPPER_ROTATION_FRACTION = 0.72;

const float REST_CURVE_ROTATION_MIN = -0.52;
const float REST_CURVE_ROTATION_MAX = 0.52;
const float REST_CURVE_FADE_END = 0.35;

// Height noise is the sole regional driver of blade length; clump never touches height (see the
// CLUMP_* block). It also gates wind bend eligibility and regional width.
const float HEIGHT_NOISE_SCALE = 1.0;
const float HEIGHT_NOISE_CONTRAST = 1.35;
const float HEIGHT_NOISE_BIAS = 0.5;
const float HEIGHT_NOISE_THIN_WIDTH = 1.0;
const float HEIGHT_NOISE_SHORT_MULTIPLIER = 0.1;
const float HEIGHT_NOISE_TALL_MULTIPLIER = 1.28;
// Damps the regional term so noise patches read as gentle swells, not cliffs.
const float REGIONAL_LENGTH_FRACTION = 0.59;

const float DEFAULT_ANIMATION_BLADE_LENGTH = 0.5075;

// Must match GrassSectionBuilder's baked heightMultiplier per height class: grass field and short
// grass (classes 0 and 1) both render at field height, tall grass (class 2) at
// GrassGeometry.TALL_PLANT_HEIGHT_MULTIPLIER.
const float TALL_PLANT_LENGTH_MULTIPLIER = 3.0;

// Segmented-style band count follows final blade length so short blades don't squish every band
// into a sliver. Roughly constant world-space band thickness, capped at the full-height count.
const float SEGMENT_MAX_COUNT = 4.0;
const float SEGMENT_MIN_BAND_HEIGHT = 0.14;

// Geometry decimation: collapse a short blade's baked stacked quads down to this many by snapping
// vertex heights to a per-blade grid. GEO_MAX_SEGMENTS matches the densest baked LOD and the quad
// height is tuned so a default-length blade maps to the full count (untouched); only shorter blades
// shed quads. Finer than the band grid, so geometry never starves a color band.
const float GEO_MAX_SEGMENTS = 5.0;
const float GEO_MIN_QUAD_HEIGHT = 0.115;

const float LEAN_RESPONSE_MIN = 0.3;
const float LEAN_RESPONSE_MAX = 0.58;

const float TRAIL_WIND_SUPPRESSION = 0.95;
const float TRAIL_CURVE_SUPPRESSION = 0.9;
const float TRAIL_FLUTTER_SUPPRESSION = 1.0;

// Per-blade flutter speed spread, in whole steps of a shared base rate (see bendWave).
const float FLUTTER_SPEED_STEPS = 64.0;
const float FLUTTER_SPEED_MIN_STEP = 58.0;
const float FLUTTER_SPEED_MAX_STEP = 70.0;

// Floor for the final blade length, in blocks. A blade may never be shorter than this, and in
// particular may never invert: the height-variation scale can drive the regional + per-blade terms
// past -1x baseBladeLength. GrassClumpField applies the same floor on the CPU.
const float MIN_BLADE_LENGTH = 0.02;

// Per-blade height variation.
// Keep this subtle. Stronger values can make the field look noisy/furry instead of grassy.
// GrassClumpField mirrors these on the CPU to predict baked snow coverage -- keep them in sync.
const float PER_BLADE_HEIGHT_MIN = 0.88;
const float PER_BLADE_HEIGHT_MAX = 1.14;
const float PER_BLADE_WIDTH_COMPENSATION = 0.12;

// Low-frequency clump coherence, inspired by Ghost of Tsushima's Voronoi grass clumps.
// This keeps nearby blades sharing some width/posture character instead of looking like
// independent random samples. The Voronoi field (grid scale 6, jitter 0.72) is precomputed
// into Sampler3's G/B/A by bake_clump.py; see sampleClump. Repeats every half noise tile (16 blocks).
//
// Clump deliberately does NOT drive blade height -- that is height noise's job alone (see
// HEIGHT_NOISE_SHORT/TALL_MULTIPLIER). The old per-clump height character and centre-to-rim dome
// made every clump read as a visible mound. Clump now owns width, lean, rest posture and sparsity;
// height comes from the noise map plus the per-blade random. Keep it that way: any clump term
// reintroduced into length must also be mirrored in GrassClumpField (baked snow prediction).
const float CLUMP_COORD_SCALE = 2.0;
const float CLUMP_WIDTH_MIN = 0.92;
const float CLUMP_WIDTH_MAX = 1.08;
const float CLUMP_LEAN_COHESION = 0.42;
const float CLUMP_REST_COHESION = 0.55;
// Resting lean toward the clump centre at the rim (radians). A sub-linear distance curve spreads
// visible curvature farther into each clump while keeping the exact centre upright and rim unchanged.
// Set CLUMP_INWARD_ROTATION to 0.0 to disable the inward lean entirely.
const float CLUMP_INWARD_ROTATION = 0.21;
const float CLUMP_INWARD_DISTANCE_CURVE = 0.55;

// Subtle camera-facing width turn. This makes grass look fuller without full billboarding.
const float CAMERA_FACE_STRENGTH = 0.38;
const float CAMERA_FACE_START_DISTANCE = 2.0;
const float CAMERA_FACE_END_DISTANCE = 42.0;
const float CAMERA_FACE_MIN_HEIGHT = 0.08;
const float MAX_LIGHTMAP_SKY = 240.0;

// Must mirror GrassGeometry.bladeWidthAt().
const float BAKED_BASE_WIDTH = 0.040;
const float BAKED_MIDDLE_WIDTH = 0.050;
const float BAKED_TIP_WIDTH = 0.013;
const float BAKED_SPLIT_FRACTION = 2.0 / 3.0;
const float BAKED_SEGMENTED_WIDTH = 0.050;
const float TAPERED_WIDTH_SCALE = 0.8947368;

vec2 noisePixelCenter(vec2 pixel, vec2 textureSizePixels) {
    return (mod(pixel, textureSizePixels) + 0.5) / textureSizePixels;
}

// Safe path: manual tiled bilinear sampling. This does not depend on sampler wrap mode.
float sampleManualSmoothNoise(vec2 uv) {
    vec2 textureSizePixels = vec2(textureSize(Sampler3, 0));
    vec2 pixel = fract(uv) * textureSizePixels - 0.5;
    vec2 pixelFloor = floor(pixel);
    vec2 blend = smoothstep(vec2(0.0), vec2(1.0), fract(pixel));

    float bottomLeft = texture(Sampler3, noisePixelCenter(pixelFloor, textureSizePixels)).r;
    float bottomRight = texture(Sampler3, noisePixelCenter(pixelFloor + vec2(1.0, 0.0), textureSizePixels)).r;
    float topLeft = texture(Sampler3, noisePixelCenter(pixelFloor + vec2(0.0, 1.0), textureSizePixels)).r;
    float topRight = texture(Sampler3, noisePixelCenter(pixelFloor + vec2(1.0, 1.0), textureSizePixels)).r;

    float bottom = mix(bottomLeft, bottomRight, blend.x);
    float top = mix(topLeft, topRight, blend.x);

    return mix(bottom, top, blend.y);
}

// Fast path: requires Sampler3 to be LINEAR filtered and REPEAT wrapped.
// Keep disabled if the motion looks wrong.
// Warping the lookup through smoothstep makes the hardware's linear unit reproduce the manual
// path's smoothstep interpolation in one fetch instead of four. Plain hardware-linear has a
// derivative discontinuity at every texel boundary, which reads as a velocity jump at low wind.
float sampleHardwareLinearNoise(vec2 uv) {
    vec2 size = vec2(textureSize(Sampler3, 0));
    vec2 pixel = fract(uv) * size - 0.5;
    vec2 base = floor(pixel);
    vec2 blend = smoothstep(vec2(0.0), vec2(1.0), fract(pixel));
    return texture(Sampler3, (base + blend + 0.5) / size).r;
}

float sampleNoise(vec2 uv) {
#if USE_HARDWARE_LINEAR_NOISE
    return sampleHardwareLinearNoise(uv);
#else
    return sampleManualSmoothNoise(uv);
#endif
}

// Stationary field used for regional blade height and width. This must not scroll.
float stationaryHeightNoise(vec2 coord) {
    float noise = sampleNoise(coord * HEIGHT_NOISE_SCALE);
    noise = clamp((noise - HEIGHT_NOISE_BIAS) * HEIGHT_NOISE_CONTRAST + HEIGHT_NOISE_BIAS, 0.0, 1.0);
    return smoothstep(0.0, 1.0, noise);
}

// Half-width around the spine. Pass BAKED_TIP_WIDTH + regionalWidth 1.0 to recover the baked
// centerline (must mirror GrassGeometry.bladeWidthAt()); pass tipWidth 0.0 for the drawn blade so a
// tapered tip ends in a true point instead of a flat top edge.
float bladeWidth(float h, float tipWidth, float regionalWidth) {
    if (StyleParams.x > 0.5) {
        return BAKED_SEGMENTED_WIDTH * WindParams2.w * regionalWidth;
    }

    float taperedWidth = WindParams2.w * TAPERED_WIDTH_SCALE * regionalWidth;
    if (h <= BAKED_SPLIT_FRACTION) {
        return mix(BAKED_BASE_WIDTH, BAKED_MIDDLE_WIDTH, h / BAKED_SPLIT_FRACTION) * taperedWidth;
    }

    return mix(
        BAKED_MIDDLE_WIDTH,
        tipWidth,
        (h - BAKED_SPLIT_FRACTION) / (1.0 - BAKED_SPLIT_FRACTION)
    ) * taperedWidth;
}

float hash2D(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Interpolate unit directions around the circle instead of normalizing a weighted sum. A weighted
// sum becomes nearly zero when rest lean opposes wind, making its normalized direction flip by pi.
vec2 mixDirection(vec2 fromDir, vec2 toDir, float amount) {
    float angle = atan(
        fromDir.x * toDir.y - fromDir.y * toDir.x,
        dot(fromDir, toDir)
    ) * clamp(amount, 0.0, 1.0);
    float sine = sin(angle);
    float cosine = cos(angle);
    return vec2(
        fromDir.x * cosine - fromDir.y * sine,
        fromDir.x * sine + fromDir.y * cosine
    );
}

// clump.x/y/z (per-blade Voronoi character) is baked into Sampler3's G/B/A by bake_clump.py, so the
// 3x3 Voronoi scan doesn't run per vertex. Point-fetch at the texel center so the per-cell values
// don't bilinear-smear across clump borders, independent of the sampler filter.
vec3 sampleClump(vec2 coord) {
    vec2 textureSizePixels = vec2(textureSize(Sampler3, 0));
    vec2 pixel = floor(fract(coord) * textureSizePixels);
    return texture(Sampler3, noisePixelCenter(pixel, textureSizePixels)).gba;
}

// Direction from a blade toward its clump centre. The baked distance field (clump.z, the A channel)
// rises away from the centre, so its negative gradient points inward. Central differences a few texels
// apart lift the gradient above 8-bit quantisation; a clump cell (~85 texels) is far wider, so the
// samples stay inside it. Returns 0 on the ridge between cells, where the inward direction is undefined.
vec2 clumpToCenterDir(vec2 coord) {
    vec2 texStep = 2.0 / vec2(textureSize(Sampler3, 0));
    float zxp = sampleClump(coord + vec2(texStep.x, 0.0)).z;
    float zxn = sampleClump(coord - vec2(texStep.x, 0.0)).z;
    float zyp = sampleClump(coord + vec2(0.0, texStep.y)).z;
    float zyn = sampleClump(coord - vec2(0.0, texStep.y)).z;
    vec2 grad = vec2(zxp - zxn, zyp - zyn);
    float len = length(grad);
    return len > 0.0001 ? -grad / len : vec2(0.0);
}

vec3 cubicBezier(vec3 p0, vec3 p1, vec3 p2, vec3 p3, float t) {
    float invT = 1.0 - t;

    return invT * invT * invT * p0
         + 3.0 * invT * invT * t * p1
         + 3.0 * invT * t * t * p2
         + t * t * t * p3;
}

vec3 rotatedSpinePoint(
        vec3 basePoint,
        vec2 dir,
        float visualLength,
        float animationLength,
        float height,
        float rotation) {
    vec3 point = basePoint;
    point.xz += dir * (sin(rotation) * animationLength * height);
    point.y += cos(rotation) * visualLength * height;
    return point;
}

float windCurveResponse(float rotation) {
    float rise = smoothstep(0.0, WIND_CURVE_PEAK_ROTATION, rotation);
    float fall = 1.0 - smoothstep(WIND_CURVE_PEAK_ROTATION, MAX_ROTATION_RADIANS, rotation);
    return rise * fall;
}

vec2 cameraFacingSideDir(vec3 center, vec2 originalSideDir, float height) {
    // Position + ModelOffset is camera-relative in this pipeline, so camera XZ is approximately 0.
    vec2 toCamera = -center.xz;
    float dist = length(toCamera);

    if (dist < 0.001 || height < CAMERA_FACE_MIN_HEIGHT) {
        return originalSideDir;
    }

    toCamera /= dist;

    // Horizontal side direction for a vertical quad whose face points toward the camera.
    vec2 cameraSideDir = vec2(-toCamera.y, toCamera.x);

    // Keep the result in the same hemisphere as the baked side direction to avoid flips.
    if (dot(cameraSideDir, originalSideDir) < 0.0) {
        cameraSideDir = -cameraSideDir;
    }

    // Only help when the blade is relatively edge-on to the camera.
    float edgeOn = 1.0 - abs(dot(originalSideDir, cameraSideDir));

    // Fade out with distance to reduce far-field shimmer while rotating.
    float distanceFade = 1.0 - smoothstep(
        CAMERA_FACE_START_DISTANCE,
        CAMERA_FACE_END_DISTANCE,
        dist
    );

    float amount = CAMERA_FACE_STRENGTH * edgeOn * distanceFade;

    return normalize(mix(originalSideDir, cameraSideDir, amount));
}

float skyWindResponse(ivec2 lightUv) {
    return clamp(float(lightUv.y) / MAX_LIGHTMAP_SKY, 0.0, 1.0);
}

void main() {
    // STEP 1: Wind inputs.
    float windIntensity = max(StyleParams.y, 0.0) * skyWindResponse(UV2);
    float windAmount = clamp(windIntensity, 0.0, 1.0);
    float noiseBias = clamp(windIntensity / MAX_WIND_INTENSITY, 0.0, 1.0);

    vec2 windDirRaw = WindParams.xy;
    vec2 windDir = length(windDirRaw) > 0.001 ? normalize(windDirRaw) : vec2(1.0, 0.0);

    // STEP 2: Decode the baked vertex.
    // Color.a packs: 1 side bit, 2 height-class bits, 5 angle bits.
    // Normal.xy packs stable world-noise coordinates; Normal.z is the blade height fraction.
    vec3 pos = Position + ModelOffset;
    float height = clamp(Normal.z, 0.0, 1.0);

    float packedBladeData = floor(Color.a * 255.0 + 0.5);
    float rightSide = step(128.0, packedBladeData);
    float sideSign = mix(-1.0, 1.0, rightSide);

    float bladeDataWithoutSide = packedBladeData - rightSide * 128.0;
    float heightClass = floor(bladeDataWithoutSide / 32.0);
    float angleBucket = bladeDataWithoutSide - heightClass * 32.0;

    float sideAngle = angleBucket / 31.0 * PI2;
    vec2 originalSideDir = vec2(cos(sideAngle), sin(sideAngle));

    noiseCoord = Normal.xy * 0.5 + 0.5;
    // bladeHeight is emitted below as geoHeight (the decimation-snapped height), so bands and the
    // gradient track the vertices actually drawn.

    // STEP 3: Regional + per-blade height/width field.
    float heightNoise = stationaryHeightNoise(noiseCoord);
    vec2 clumpCoord = noiseCoord * CLUMP_COORD_SCALE;
    vec3 clump = sampleClump(clumpCoord);
    float clumpInfluence = 0.6 + 0.4 * (1.0 - smoothstep(0.25, 0.85, clump.z));
    float clumpWidthMultiplier = mix(1.0, mix(CLUMP_WIDTH_MIN, CLUMP_WIDTH_MAX, smoothstep(0.0, 1.0, clump.y)), clumpInfluence);
    // Regional length comes from the stationary height noise alone.
    float heightMultiplier = mix(HEIGHT_NOISE_SHORT_MULTIPLIER, HEIGHT_NOISE_TALL_MULTIPLIER, heightNoise);

    // Short grass/fern (heightClass 1) render at grass-field height; only tall grass stays taller.
    float bladeLengthMultiplier = heightClass < 1.5 ? 1.0 : TALL_PLANT_LENGTH_MULTIPLIER;

    float baseBladeLength = StyleParams.z * bladeLengthMultiplier;

    // Stable per-blade random. Tied to world-locked noiseCoord plus baked blade identity,
    // so it does not shimmer frame-to-frame.
    float bladeHeightRandom = hash2D(
        noiseCoord + vec2(angleBucket * 0.071, heightClass * 13.37)
    );

    float shapedBladeRandom = smoothstep(0.0, 1.0, bladeHeightRandom);

    float perBladeHeightMultiplier = mix(
        PER_BLADE_HEIGHT_MIN,
        PER_BLADE_HEIGHT_MAX,
        shapedBladeRandom
    );

    // Shorter blades become slightly wider; taller blades become slightly thinner.
    // This keeps density visually stable instead of making tall blades dominate.
    float perBladeWidthMultiplier = mix(
        1.0 + PER_BLADE_WIDTH_COMPENSATION,
        1.0 - PER_BLADE_WIDTH_COMPENSATION,
        shapedBladeRandom
    );

    float regionalWidth = mix(HEIGHT_NOISE_THIN_WIDTH, 1.0, heightNoise)
            * clumpWidthMultiplier
            * perBladeWidthMultiplier;

    // Noise-driven regional length: broad tall/short patches from the stationary height field,
    // damped so they read as swells. Clump contributes nothing here by design.
    float regionalExtraLength = baseBladeLength * (heightMultiplier - 1.0) * REGIONAL_LENGTH_FRACTION;
    float perBladeExtraLength = baseBladeLength * (perBladeHeightMultiplier - 1.0);
    // GradientParams.w is the user height-variation scale: 1.0 = default look, 0 = uniform blades.
    float totalExtraLength = (regionalExtraLength + perBladeExtraLength) * GradientParams.w;

    // Clamp the length, then feed the clamp back into the displacement below. Both terms are
    // negative in short regions, and GradientParams.w scales them past -1x baseBladeLength at high
    // height-variation -- displacing by the raw value inverts the blade so it hangs below the block.
    float bladeLength = max(baseBladeLength + totalExtraLength, MIN_BLADE_LENGTH);
    totalExtraLength = bladeLength - baseBladeLength;

    // GPU decimation for short blades. The CPU bakes the same stacked-quad count for every blade,
    // so a blade the shader shrinks keeps quads it doesn't need -- sub-pixel triangles that waste
    // rasterization. Snap each vertex's height to a per-blade grid that follows final length: the
    // spare subdivisions on short blades collapse into zero-area (degenerate) quads the GPU skips.
    // Full-length blades map to >= the baked count, so they're untouched. The buffer's vertex count
    // is unchanged (a shader can't drop verts) -- this cuts the overdraw, which is the real cost.
    float geoSegments = clamp(floor(bladeLength / GEO_MIN_QUAD_HEIGHT), 1.0, GEO_MAX_SEGMENTS);
    float geoHeight = floor(height * geoSegments + 0.5) / geoSegments;
    // Shade at the drawn (snapped) height so bands/gradient track the collapsed geometry. Root
    // reconstruction below still uses the true baked height, or the root wouldn't cancel to the
    // block base and collapsed verts wouldn't coincide; only the spine climb (bezier) uses geoHeight.
    bladeHeight = geoHeight;

    // Move along blade height while keeping the root planted because height == 0 at the base.
    pos.y += totalExtraLength * height;

    // STEP 4: Recover the true CPU-baked centerline.
    //
    // Important: use baked width for subtracting the original side offset. Then use finalWidth
    // later when restoring width around the curved spine. This avoids centerline drift when the
    // shader changes visual width.
    float bakedWidth = bladeWidth(height, BAKED_TIP_WIDTH, 1.0);
    // Both styles draw a constant-width strip; the silhouette (taper vs rectangle) comes from the
    // shape texture's alpha in the fragment shader, not from geometry. Tapering here as well would
    // apply the taper twice. bakedWidth stays tapered so the centerline recovered from the
    // CPU-baked quad (which is still tapered) doesn't drift.
    float drawnWidth = StyleParams.x > 0.5
            ? BAKED_SEGMENTED_WIDTH * WindParams2.w
            : BAKED_BASE_WIDTH * WindParams2.w * TAPERED_WIDTH_SCALE;
    float finalWidth = drawnWidth * regionalWidth;

    vec3 sourceCenter = pos;
    sourceCenter.xz -= originalSideDir * sideSign * bakedWidth;

    // STEP 5: Scrolling wind field.
    // Wind speed both pushes sampled noise toward white and increases scroll speed in Java.
    // Per-blade lean response breaks up dense areas so nearby blades do not move in lockstep.
    vec2 noiseUv = noiseCoord * WindParams2.z + WindParams2.xy;
    float windNoise = sampleNoise(noiseUv);

    // Brightness shimmer: shape the same scrolling noise and hand it to the fragment shader.
    float shapedWave = clamp((windNoise - COLOR_WAVE_BIAS) * COLOR_WAVE_CONTRAST + COLOR_WAVE_BIAS, 0.0, 1.0);
    colorWave = smoothstep(-COLOR_WAVE_SOFTNESS, 1.0 + COLOR_WAVE_SOFTNESS, shapedWave);

    float localWind = mix(windNoise, 1.0, noiseBias);
    float leanRandom = mix(
        hash2D(noiseCoord + vec2(43.17, 11.91)),
        clump.y,
        CLUMP_LEAN_COHESION * clumpInfluence
    );
    float leanResponse = mix(
        LEAN_RESPONSE_MIN,
        LEAN_RESPONSE_MAX,
        leanRandom
    );

    float resistedWind = localWind * windAmount * leanResponse;
    float windRotation = clamp(resistedWind, 0.0, 1.0) * MAX_ROTATION_RADIANS;

    // STEP 6: Entity interaction trail.
    // Java maintains Sampler4 as a small world-locked field. RG stores lean direction,
    // B stores remembered strength, and the field fades every frame.
    vec4 trailParams = EntityPushers[0];

    // Skip the field fetch entirely when the trail system is inactive (strength 0). trailParams.w is
    // a uniform, so this branch is coherent across the draw. Defaults leave every term downstream unchanged.
    vec2 trailDir = windDir;
    float trailEffect = 0.0;
    if (trailParams.w > 0.0) {
        vec2 trailUv = (sourceCenter.xz - trailParams.xy) * trailParams.z;
        vec2 trailInside = step(vec2(0.0), trailUv) * step(trailUv, vec2(1.0));
        float trailMask = trailInside.x * trailInside.y;

        vec4 trailSample = texture(Sampler4, trailUv);

        vec2 sampledDir = trailSample.rg * 2.0 - 1.0;
        float sampledLen = length(sampledDir);
        trailDir = sampledLen > 0.001 ? sampledDir / sampledLen : windDir;

        trailEffect = clamp(trailSample.b * trailMask * trailParams.w, 0.0, 1.0);
    }

    float trailWindMultiplier = 1.0 - trailEffect * TRAIL_WIND_SUPPRESSION;
    resistedWind *= trailWindMultiplier;
    windRotation *= trailWindMultiplier;

    float trailRotation = trailEffect * MAX_ROTATION_RADIANS;

    // Resting tuft: lean each blade toward its clump centre so a clump reads as a rounded mound
    // instead of every blade curving the same way. Bias the centre-distance upward so middle blades
    // curve visibly too; rim blades still lean most, and wind takes over as it rises.
    vec2 toClumpCenter = clumpToCenterDir(clumpCoord);
    float curvedClumpDistance = pow(clamp(clump.z, 0.0, 1.0), CLUMP_INWARD_DISTANCE_CURVE);
    float inwardRotation = curvedClumpDistance * CLUMP_INWARD_ROTATION * (1.0 - windAmount);

    vec2 leanVector = windDir * windRotation + trailDir * trailRotation
            + toClumpCenter * inwardRotation;
    float leanLength = length(leanVector);
    float rotation = clamp(leanLength, 0.0, MAX_ROTATION_RADIANS);

    // Keep the force sum for lean magnitude, but blend its direction explicitly. Normalizing the
    // sum made blades whose rest lean opposes the wind turn around almost instantly at cancellation.
    float activeRotation = windRotation + trailRotation;
    float trailDirectionMix = trailRotation / max(activeRotation, 0.0001);
    vec2 activeDir = mixDirection(windDir, trailDir, trailDirectionMix);
    float restDirLength = length(toClumpCenter);
    vec2 restDir = restDirLength > 0.001 ? toClumpCenter / restDirLength : activeDir;
    float activeDirectionMix = activeRotation / max(inwardRotation + activeRotation, 0.0001);
    vec2 leanDir = mixDirection(restDir, activeDir, activeDirectionMix);
    vec2 crossLeanDir = vec2(-leanDir.y, leanDir.x);

    windForceMagnitude = clamp(max(resistedWind, trailEffect), 0.0, 1.0);

    // STEP 7: Build a Bezier spine.
    segmentCount = clamp(floor(bladeLength / SEGMENT_MIN_BAND_HEIGHT), 1.0, SEGMENT_MAX_COUNT);
    float animationBladeLength =
            max(bladeLength, DEFAULT_ANIMATION_BLADE_LENGTH * bladeLengthMultiplier);

    vec3 basePoint = sourceCenter;
    basePoint.y -= bladeLength * height;

    float noiseBendEligibility = smoothstep(BEND_MIN_HEIGHT_NOISE, BEND_FULL_HEIGHT_NOISE, heightNoise);
    float plantBendEligibility = step(0.5, heightClass);
    float bendEligibility = max(noiseBendEligibility, plantBendEligibility);

    float windCurveRotation = WIND_CURVE_ROTATION * windCurveResponse(rotation) * bendEligibility;
    windCurveRotation *= 1.0 - trailEffect * TRAIL_CURVE_SUPPRESSION;

    // Calm blades receive a stable random resting posture so no-wind fields are not perfectly
    // vertical. This is a curvature term, not a force, and fades as wind/interactions rise.
    float restCurveRandom = mix(
        hash2D(noiseCoord + vec2(7.13, 91.77)),
        clump.x,
        CLUMP_REST_COHESION * clumpInfluence
    );
    float restCurveFade = 1.0 - smoothstep(0.0, REST_CURVE_FADE_END, windForceMagnitude);

    float restCurveRotation = mix(
        REST_CURVE_ROTATION_MIN,
        REST_CURVE_ROTATION_MAX,
        restCurveRandom
    ) * restCurveFade * (bendEligibility + 0.25);

    restCurveRotation *= 1.0 - trailEffect * TRAIL_CURVE_SUPPRESSION;

    float tipRotation = rotation + windCurveRotation + restCurveRotation;
    vec3 tipPoint = rotatedSpinePoint(
        basePoint,
        leanDir,
        bladeLength,
        animationBladeLength,
        1.0,
        tipRotation
    );

    // High-frequency flutter is strongest before the blade is fully laid over. It offsets mostly
    // the upper control point/tip, so the base does not vibrate.
    float bendCalmness = 1.0 - smoothstep(0.25, 0.85, windForceMagnitude);
    float bendPhase = dot(noiseCoord, vec2(97.0, 151.0));
    // Per-blade flutter speed, so the field does not flutter in unison. The speed is quantised to
    // whole steps of a shared base rate: any two blades stay on a common period, so the motion keeps
    // looping instead of slowly drifting out of phase as WindParams.z accumulates.
    float speedRandom = hash2D(noiseCoord + vec2(
        angleBucket * 1.913 + 73.17,
        heightClass * 11.71 + 29.43
    ));
    float speedStep = floor(mix(
        FLUTTER_SPEED_MIN_STEP,
        FLUTTER_SPEED_MAX_STEP + 1.0,
        speedRandom
    ));
    float bendWave = sin(WindParams.z * (speedStep / FLUTTER_SPEED_STEPS) + bendPhase);

    float bend = bendWave * BEND_AMOUNT * animationBladeLength * bendEligibility * bendCalmness;
    bend *= 1.0 - trailEffect * TRAIL_FLUTTER_SUPPRESSION;

    vec2 bendOffset = crossLeanDir * bend;

    vec3 lowerControlPoint = rotatedSpinePoint(
        basePoint,
        leanDir,
        bladeLength,
        animationBladeLength,
        BEND_LOWER_CONTROL_HEIGHT,
        rotation
            + windCurveRotation * WIND_CURVE_LOWER_ROTATION_FRACTION
            + restCurveRotation * WIND_CURVE_LOWER_ROTATION_FRACTION
    );

    lowerControlPoint.xz += bendOffset * BEND_LOWER_CONTROL_FRACTION;

    vec3 upperControlPoint = rotatedSpinePoint(
        basePoint,
        leanDir,
        bladeLength,
        animationBladeLength,
        BEND_UPPER_CONTROL_HEIGHT,
        rotation
            + windCurveRotation * WIND_CURVE_UPPER_ROTATION_FRACTION
            + restCurveRotation * WIND_CURVE_UPPER_ROTATION_FRACTION
    );

    upperControlPoint.xz += bendOffset * BEND_UPPER_CONTROL_FRACTION;

    tipPoint.xz += bendOffset * BEND_TIP_FRACTION;

    vec3 bladeCenter = cubicBezier(
        basePoint,
        lowerControlPoint,
        upperControlPoint,
        tipPoint,
        geoHeight
    );

    // STEP 8: Restore final visual width around the curved spine.
    //
    // Use originalSideDir only to recover the baked centerline. For final visual width, use a
    // slightly camera-facing side direction so edge-on blades retain perceived fullness.
    pos = bladeCenter;

    vec2 visualSideDir = cameraFacingSideDir(sourceCenter, originalSideDir, height);
    pos.xz += visualSideDir * sideSign * finalWidth;

    // STEP 9: Standard outputs.
    gl_Position = ProjMat * ModelViewMat * vec4(pos, 1.0);

    sphericalVertexDistance = fog_spherical_distance(pos);
    cylindricalVertexDistance = fog_cylindrical_distance(pos);

    vertexColor = vec4(Color.rgb, 1.0) * sample_lightmap(Sampler2, UV2);
    texCoord0 = UV0;
}

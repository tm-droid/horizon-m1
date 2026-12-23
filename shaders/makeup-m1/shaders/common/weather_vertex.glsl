/* MakeUp M1 - weather_vertex.glsl
Rain and snow, lit per corner.

New in MakeUp M1. It runs MakeUp's own block lighting (solid_blocks_vertex.glsl) and the light sum
of solid_blocks_fragment.glsl in the vertex shader: a weather column is one flat sheet at most a few
blocks away, so its light and fog barely change across it, while its pixels overlap many times.
Differences from MakeUp: weather is never in shadow (direct light is already cut to a quarter in the
rain), and its fog colour is the sky gradient without the dither.

GNU Lesser General Public License v3.0
*/

#include "/lib/config.glsl"

/* Color utils */

#if defined THE_END
    #include "/lib/color_utils_end.glsl"
#elif defined NETHER
    #include "/lib/color_utils_nether.glsl"
#else
    #include "/lib/color_utils.glsl"
#endif

/* Uniforms */

uniform vec3 sunPosition;
uniform int isEyeInWater;
uniform float dayNightMix;
uniform float far;
uniform float rainStrength;
uniform float nightVision;
uniform float blindness;
uniform ivec2 eyeBrightnessSmooth;
uniform mat4 gbufferProjectionInverse;
uniform mat4 gbufferModelView;

#if MC_VERSION >= 11900
    uniform float darknessFactor;
    uniform float darknessLightFactor;
#endif

#ifdef DISTANT_HORIZONS
    uniform int dhRenderDistance;
#endif

#ifdef VOXY
    uniform int vxRenderDistance;
#endif

#ifdef DYN_HAND_LIGHT
    uniform int heldItemId;
    uniform int heldItemId2;
#endif

#ifdef UNKNOWN_DIM
    uniform sampler2D lightmap;
#endif

#ifdef NETHER
    uniform vec3 fogColor;
#endif

#if defined IS_IRIS && defined THE_END && MC_VERSION >= 12109
    uniform float endFlashIntensity;
#endif

/* Ins / Outs */

varying vec2 texcoord;
varying vec4 weatherLight;  // What the texture is multiplied by
varying vec3 weatherFog;  // What is added to it

/* Utility functions */

#if AA_TYPE > 0
    #include "/src/taa_offset.glsl"
#endif

#include "/lib/basic_utils.glsl"
#include "/lib/luma.glsl"

// MAIN FUNCTION ------------------

void main() {
    vec2 eyeBrightSmoothFloat = vec2(eyeBrightnessSmooth);
    vec3 zenithSkyColor;
    vec3 horizonSkyColor;
    float visibleSky;

    // Outputs of the shared lighting code
    vec4 tintColor;
    vec3 directLightColor;
    vec3 candleColor;
    float directLightStrength;
    vec3 omniLight;
    float frogAdjust;

    #include "/src/basiccoords_vertex.glsl"
    #include "/src/position_vertex.glsl"
    #include "/src/hi_sky.glsl"
    #include "/src/low_sky.glsl"
    #include "/src/light_vertex.glsl"
    #include "/src/fog_vertex.glsl"

    vec3 realLight = omniLight +
        (directLightColor * directLightStrength) * (1.0 - (rainStrength * 0.75)) +
        candleColor;

    vec3 light = tintColor.rgb * mix(realLight, vec3(1.0), nightVision * 0.125);
    light *= mix(vec3(1.0), vec3(NV_COLOR_R, NV_COLOR_G, NV_COLOR_B), nightVision);

    // Fog, as in finalcolor.glsl
    vec3 fogTint = vec3(0.0);
    float fogAmount = 0.0;
    #if defined THE_END
        if(isEyeInWater == 0 && FOG_ADJUST < 15.0) {
            fogTint = ZENITH_DAY_COLOR;
            fogAmount = frogAdjust;
        }
    #elif defined NETHER
        if(isEyeInWater == 0 && FOG_ADJUST < 15.0) {
            fogTint = mix(fogColor * 0.1, vec3(1.0), 0.04);
            fogAmount = frogAdjust;
        }
    #elif defined FOG_ACTIVE
        if(isEyeInWater == 0) {
            float n_u = clamp(dot(normalize(viewPos), normalize(gbufferModelView[1].xyz)), 0.0, 1.0);
            fogTint = xyzToRgb(mix(horizonSkyColor, zenithSkyColor, smoothstep(0.0, 1.0, pow(n_u, 0.333))));
            fogAmount = frogAdjust;
            #if MC_VERSION >= 11900
                if(darknessFactor > .01) {
                    fogTint = vec3(0.0);
                }
            #endif
        }
    #endif

    float visible = 1.0;
    #if MC_VERSION >= 11900
        if(blindness > .01 || darknessFactor > .01) {
            visible = clamp(1.0 - max(blindness, darknessLightFactor) * gl_FogFragCoord * 0.24, 0.0, 1.0);
        }
    #else
        if(blindness > .01) {
            visible = clamp(1.0 - blindness * gl_FogFragCoord * 0.24, 0.0, 1.0);
        }
    #endif

    weatherLight = vec4(light * (1.0 - fogAmount) * visible, tintColor.a * 0.5);
    weatherFog = fogTint * fogAmount * visible;
}

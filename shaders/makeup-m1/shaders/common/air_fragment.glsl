/* MakeUp M1 - air_fragment.glsl
What lies between the camera and the scene: water, lava and snow fog, blindness and volumetric light.
Then the bloom.

Changed in MakeUp M1 (MakeUp's composite_fragment.glsl and composite1_fragment.glsl). Every effect
here scales the picture and adds a colour, so they are gathered into `keep` and `add`. That lets two
passes share them: the bloom source, at an eighth of the size (BLOOM_SOURCE_PASS), and the picture,
which gets its bloom in the same pass.
*/

#include "/lib/config.glsl"

/* Color utils */

#ifdef THE_END
    #include "/lib/color_utils_end.glsl"
#elif defined NETHER
    #include "/lib/color_utils_nether.glsl"
#else
    #include "/lib/color_utils.glsl"
#endif

/* Uniforms */

uniform sampler2D colortex1;
#ifdef BLOOM
    #ifdef BLOOM_SOURCE_PASS
        uniform float pixelSizeX;
        uniform float pixelSizeY;
    #else
        uniform sampler2D colortex8;
        uniform float aspectRatioInverse;
    #endif
#endif
uniform float far;
uniform float near;
uniform float blindness;
uniform float rainStrength;
uniform sampler2D depthtex0;
uniform int isEyeInWater;
uniform ivec2 eyeBrightnessSmooth;

#if MC_VERSION >= 11900
    uniform float darknessFactor;
#endif

#if VOL_LIGHT == 1 && !defined NETHER
    uniform sampler2D depthtex1;
    uniform vec3 sunPosition;
    uniform vec3 moonPosition;
    uniform float dayNightMix;
    uniform mat4 gbufferProjectionInverse;
    uniform mat4 gbufferModelViewInverse;
    uniform mat4 gbufferModelView;
    uniform float volumetricDayMixer;
#endif

#if VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER
    uniform float dayNightMix;
    uniform mat4 gbufferProjectionInverse;
    uniform mat4 gbufferModelViewInverse;
    uniform mat4 gbufferModelView;
    uniform float volumetricDayMixer;
    uniform vec3 shadowLightPosition;
    uniform mat4 shadowModelView;
    uniform mat4 shadowProjection;
    uniform sampler2DShadow shadowtex1;

    #if defined COLORED_SHADOW
        uniform sampler2DShadow shadowtex0;
        uniform sampler2D shadowcolor0;
    #endif
#endif

/* Ins / Outs */

varying vec2 texcoord;
varying vec3 directLightColor;
varying float exposure;

#if VOL_LIGHT == 1 && !defined NETHER
    varying vec3 volumetricLightColor;
    varying vec2 lightpos;
    varying vec3 astroLightPos;
#endif

#if VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER
    varying vec3 volumetricLightColor;
#endif

#if (VOL_LIGHT == 1 && !defined NETHER) || (VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER)
    varying mat4 modeli_times_projectioni;
#endif

/* Utility functions */

#include "/lib/basic_utils.glsl"
#include "/lib/depth.glsl"

#include "/lib/dither.glsl"

#ifdef BLOOM
    #ifdef BLOOM_SOURCE_PASS
        #include "/lib/luma.glsl"
    #else
        #include "/lib/bloom.glsl"
    #endif
#endif

#if (VOL_LIGHT == 1 && !defined NETHER) || (VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER)
    #include "/lib/volumetric_light.glsl"
#endif

// The picture becomes `picture * keep + add`. This mixes `color` over it.
void airMix(inout float keep, inout vec3 add, vec3 color, float amount) {
    keep *= 1.0 - amount;
    add = mix(add, color, amount);
}

// MAIN FUNCTION ------------------

void main() {
    float keep = 1.0;
    vec3 add = vec3(0.0);
    float d = texture2DLod(depthtex0, texcoord, 0).r;
    float linearDepth = ld(d);

    vec2 eyeBrightSmoothFloat = vec2(eyeBrightnessSmooth);

    // Depth to distance
    float screen_distance = linearDepth * far * 0.5;

    // Underwater fog
    if(isEyeInWater == 1) {
        float waterAbsorption = clamp(1.0 - pow(1.001 - linearDepth, 5.0 + (4.0 * WATER_ABSORPTION)), 0.0, 1.0);

        airMix(keep, add, WATER_COLOR * directLightColor * ((eyeBrightSmoothFloat.y * .8 + 48) * 0.004166666666666667), waterAbsorption);

    } else if(isEyeInWater == 2) {
        airMix(keep, add, vec3(1.0, .1, 0.0), clamp(sqrt(linearDepth * far * 0.125), 0.0, 1.0));
    }

    #if MC_VERSION >= 11900
        // if((blindness > .01 || darknessFactor > .01) && linearDepth > 0.999) {
        if((blindness > .01 || darknessFactor > .01) && linearDepth > 0.9) {
            keep = 0.0;
            add = vec3(0.0);
        }
    #else
        if(blindness > .01 && linearDepth > 0.999) {
            keep = 0.0;
            add = vec3(0.0);
        }
    #endif

    #if (VOL_LIGHT == 1 && !defined NETHER) || (VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER)
        #if AA_TYPE > 0
           float dither = shiftedDither17(gl_FragCoord.xy);
        #else
            float dither = rDither(gl_FragCoord.xy);
        #endif
    #endif

    #if VOL_LIGHT == 1 && !defined NETHER
        #if defined THE_END
            float volumetricLight = 0.1;
            if(d > 0.9999) {
                volumetricLight = 0.5;
            }
        #endif

        vec4 centerFarPlanePos = modeli_times_projectioni * (vec4(0.5, 0.5, 1.0, 1.0) * 2.0 - 1.0);
        vec3 centerEyeDirection = normalize(centerFarPlanePos.xyz);

        vec4 farPlaneClipPos = modeli_times_projectioni * (vec4(texcoord, 1.0, 1.0) * 2.0 - 1.0);
        vec3 eyeDirection = normalize(farPlaneClipPos.xyz);

        #if defined THE_END
            // Fixed light source position in sky for intensity calculation
            vec3 auxVector =
                normalize((gbufferModelViewInverse * gbufferModelView * vec4(0.0, 0.89442719, 0.4472136, 0.0)).xyz);
            float volumetricIntensity =
                clamp(dot(centerEyeDirection, auxVector), 0.0, 1.0);

            volumetricIntensity *= clamp(dot(eyeDirection, auxVector), 0.0, 1.0);

            volumetricIntensity *= 0.666;

            add += (volumetricLightColor * volumetricLight * volumetricIntensity * 2.0);
        #else
            // Light source position for depth based godrays intensity calculation
            vec3 auxVector =
                normalize((gbufferModelViewInverse * vec4(astroLightPos, 0.0)).xyz);
            float volumetricIntensity =
                clamp(dot(centerEyeDirection, auxVector), 0.0, 1.0);
            volumetricIntensity *= dot(eyeDirection, auxVector);
            volumetricIntensity =
                pow(clamp(volumetricIntensity, 0.0, 1.0), volumetricDayMixer) * 0.5 * abs(dayNightMix * 2.0 - 1.0) * (1.0 - rainStrength);

            // MakeUp M1: no samples where there is no light to add (facing away from the sun, rain)
            if(volumetricIntensity > 0.0) {
                float volumetricLight = ssGodrays(dither);
                airMix(keep, add, volumetricLightColor * volumetricLight, volumetricIntensity * (volumetricLight * 0.5 + 0.5));
            }
        #endif
    #endif

    #if VOL_LIGHT == 2 && defined SHADOW_CASTING && !defined NETHER
        #if defined COLORED_SHADOW
            vec3 volumetricLight = get_volumetric_color_light(dither, screen_distance, modeli_times_projectioni);
        #else
            float volumetricLight = get_volumetric_light(dither, screen_distance, modeli_times_projectioni);
        #endif

        // Volumetric intensity adjustments

        vec4 farPlaneClipPos = modeli_times_projectioni * (vec4(texcoord, 1.0, 1.0) * 2.0 - 1.0);
        vec3 eyeDirection = normalize(farPlaneClipPos.xyz);

        #if defined THE_END
            // Fixed light source position in sky for volumetrics intensity calculation (The End)
            float volumetricIntensity = dot(eyeDirection, normalize((gbufferModelViewInverse * gbufferModelView * vec4(0.0, 0.89442719, 0.4472136, 0.0)).xyz));
        #else
            // Light source position for volumetrics intensity calculation
            float volumetricIntensity = dot(eyeDirection, normalize((gbufferModelViewInverse * vec4(shadowLightPosition, 0.0)).xyz));
        #endif

        #if defined THE_END
            volumetricIntensity =
                ((squarePow(clamp((volumetricIntensity + .666667) * 0.6, 0.0, 1.0)) * 0.5));
            add += (volumetricLightColor * volumetricLight * volumetricIntensity * 2.0);
        #else
            volumetricIntensity =
                pow(clamp((volumetricIntensity + 0.5) * 0.666666666666666, 0.0, 1.0), volumetricDayMixer) * 0.6 * abs(dayNightMix * 2.0 - 1.0);

            #if defined COLORED_SHADOW
                float volumetricAmount = dot(volumetricLight, vec3(0.3333333333)) * 0.5 + 0.5;
            #else
                float volumetricAmount = volumetricLight * 0.5 + 0.5;
            #endif
            airMix(keep, add, volumetricLightColor * volumetricLight, volumetricIntensity * volumetricAmount * (1.0 - rainStrength));
        #endif
    #endif

    // Inside powder snow
    if(isEyeInWater == 3) {
        #ifdef BLOOM
            airMix(keep, add, vec3(0.7, 0.8, 1.0) / exposure, clamp(screen_distance, 0.0, 1.0));
        #else
            airMix(keep, add, vec3(0.85, 0.9, 0.6), clamp(screen_distance, 0.0, 1.0));
        #endif
    }

    #ifdef BLOOM_SOURCE_PASS
        // Sixteen filtered reads cover the 8 x 8 pixels under this one, each kept if bright enough.
        vec3 bright = vec3(0.0);
        #ifdef BLOOM
            for (int y = 0; y < 4; y++) {
                for (int x = 0; x < 4; x++) {
                    vec2 offset = (vec2(float(x), float(y)) * 2.0 - 3.0) * vec2(pixelSizeX, pixelSizeY);
                    vec3 color = clamp(texture2DLod(colortex1, texcoord + offset, 0.0).rgb * keep + add, vec3(0.0), vec3(50.0));
                    bright += color * smoothstep(0.85, 1.0, luma(color * exposure));
                }
            }
        #endif
        /* DRAWBUFFERS:8 */
        gl_FragData[0] = vec4(bright * (0.5 * 0.0625), 1.0);
    #else
        vec3 blockColor = texture2DLod(colortex1, texcoord, 0.0).rgb * keep + add;
        #ifdef BLOOM
            #if AA_TYPE > 0
                float bloomDither = shiftedSemiblue(gl_FragCoord.xy);
            #else
                float bloomDither = semiblue(gl_FragCoord.xy);
            #endif
            blockColor += mipmap_bloom(colortex8, texcoord, bloomDither);
        #endif
        /* DRAWBUFFERS:1 */
        gl_FragData[0] = vec4(clamp(blockColor, vec3(0.0), vec3(50.0)), 1.0);
    #endif
}

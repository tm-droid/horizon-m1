/* MakeUp M1 - exposure_fragment.glsl
Auto-exposure, in a buffer of one pixel.

New in MakeUp M1. MakeUp shrinks the whole picture through a chain of mipmaps, reads five points of
the smallest and stores the result in every pixel of a full-size buffer. This reads 256 points on a
grid that moves each frame. The value is smoothed over about a second either way.

GNU Lesser General Public License v3.0
*/

#include "/lib/config.glsl"

uniform sampler2D colortex1;
uniform sampler2D gaux3;
uniform float frameTime;
uniform int frameMod;

varying vec2 texcoord;

#include "/lib/luma.glsl"

void main() {
    vec2 shift = fract(vec2(0.5) + float(frameMod) * vec2(0.75487766624669276, 0.569840290998));
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 16; y++) {
        for (int x = 0; x < 16; x++) {
            sum += texture2DLod(colortex1, (vec2(float(x), float(y)) + shift) * 0.0625, 0.0).rgb;
        }
    }

    // MakeUp adds up five averages of the picture
    float exposure = clamp(luma(sum) * (5.0 / 256.0), 0.0005, 100.0);
    float prev_exposure = texture2DLod(gaux3, vec2(0.5), 0.0).r;

    exposure = (exp(-exposure) * 3.03) + 0.6;
    exposure = mix(exposure, prev_exposure, exp(-frameTime * 1.25));

    /* DRAWBUFFERS:6 */
    gl_FragData[0] = vec4(exposure, 0.0, 0.0, 0.0);
}

/* MakeUp M1 - weather_fragment.glsl
Rain and snow, lit in weather_vertex.glsl.

New in MakeUp M1.
GNU Lesser General Public License v3.0
*/

#include "/lib/config.glsl"

uniform sampler2D tex;

varying vec2 texcoord;
varying vec4 weatherLight;
varying vec3 weatherFog;

void main() {
    vec4 blockColor = texture2D(tex, texcoord);
    blockColor = vec4(blockColor.rgb * weatherLight.rgb + weatherFog, blockColor.a * weatherLight.a);

    /* DRAWBUFFERS:12 */
    gl_FragData[0] = clamp(blockColor, vec4(0.0), vec4(vec3(50.0), 1.0));
    gl_FragData[1] = vec4(1.0);
}

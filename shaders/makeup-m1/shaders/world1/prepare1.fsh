#version 120
#extension GL_ARB_shader_texture_lod : enable
/* MakeUp M1 - prepare1.fsh
Render: Fog colour

Javier Garduño - GNU Lesser General Public License v3.0
*/

#define THE_END
#define PREPARE1_SHADER
#define FOG_COLOR_PASS
#define NO_SHADOWS
#define SET_FOG_COLOR

#include "/common/prepare_fragment.glsl"
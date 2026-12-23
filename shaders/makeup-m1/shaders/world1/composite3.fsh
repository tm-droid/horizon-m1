#version 120
#extension GL_ARB_shader_texture_lod : enable
/* MakeUp M1 - composite3.fsh
Render: Antialiasing and motion blur

Javier Garduño - GNU Lesser General Public License v3.0
*/

#define THE_END
#define COMPOSITE3_SHADER
#define NO_SHADOWS

#include "/common/taa_fragment.glsl"

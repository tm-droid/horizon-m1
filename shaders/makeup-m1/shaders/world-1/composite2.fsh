#version 120
#extension GL_ARB_shader_texture_lod : enable
/* MakeUp M1 - composite2.fsh
Render: Water and lava fog, volumetric light, bloom

Javier Garduño - GNU Lesser General Public License v3.0
*/

#define NETHER
#define COMPOSITE2_SHADER
#define NO_SHADOWS

#include "/common/air_fragment.glsl"
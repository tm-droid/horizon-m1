#version 120
#extension GL_ARB_shader_texture_lod : enable
/* MakeUp M1 - composite1.fsh
Render: Bloom source

Javier Garduño - GNU Lesser General Public License v3.0
*/

#define NETHER
#define COMPOSITE1_SHADER
#define BLOOM_SOURCE_PASS
#define NO_SHADOWS

#include "/common/air_fragment.glsl"
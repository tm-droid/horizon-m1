#version 120
#extension GL_ARB_shader_texture_lod : enable
/* MakeUp - gbuffers_weather.fsh
Render: Weather

Javier Garduño - GNU Lesser General Public License v3.0
*/

#define THE_END
#define GBUFFER_WEATHER
#define NO_SHADOWS
#define SPECIAL_TRANS

#include "/common/weather_fragment.glsl"
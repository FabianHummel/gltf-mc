#ifndef GLTFMC_DECODE_GLSL
#define GLTFMC_DECODE_GLSL

const ivec3 GLTFMC_MARKER_RGB = ivec3(12, 34, 56);

ivec4 gltfmc_get_meta(ivec2 topLeft, int offset) {
    return ivec4(texelFetch(Sampler0, topLeft + ivec2(offset, 0), 0) * 255);
}

vec4 gltfmc_get_vec4(ivec2 topLeft, int width, int height, int i) {
    return texelFetch(Sampler0, topLeft + ivec2(i % width, height + i / width), 0);
}

int gltfmc_get_int(ivec2 topLeft, int width, int height, int i) {
    ivec4 value = ivec4(gltfmc_get_vec4(topLeft, width, height, i) * 255);
    return (value.r << 16) + (value.g << 8) + value.b;
}

float gltfmc_get_float(ivec2 topLeft, int width, int height, int i) {
    vec4 value = gltfmc_get_vec4(topLeft, width, height, i);
    return value.r * 255.0 + value.g * (255. / 256.) + value.b / 255.0 - 128.0;
}

vec3 gltfmc_get_vec3(ivec2 topLeft, int width, int height, int i) {
    return vec3(
        gltfmc_get_float(topLeft, width, height, i * 3),
        gltfmc_get_float(topLeft, width, height, i * 3 + 1),
        gltfmc_get_float(topLeft, width, height, i * 3 + 2));
}

mat4 gltfmc_get_mat4(ivec2 topLeft, int width, int height, int i) {
    return mat4(
        gltfmc_get_float(topLeft, width, height, i * 12),
        gltfmc_get_float(topLeft, width, height, i * 12 + 4),
        gltfmc_get_float(topLeft, width, height, i * 12 + 8),
        0.0,
        gltfmc_get_float(topLeft, width, height, i * 12 + 1),
        gltfmc_get_float(topLeft, width, height, i * 12 + 5),
        gltfmc_get_float(topLeft, width, height, i * 12 + 9),
        0.0,
        gltfmc_get_float(topLeft, width, height, i * 12 + 2),
        gltfmc_get_float(topLeft, width, height, i * 12 + 6),
        gltfmc_get_float(topLeft, width, height, i * 12 + 10),
        0.0,
        gltfmc_get_float(topLeft, width, height, i * 12 + 3),
        gltfmc_get_float(topLeft, width, height, i * 12 + 7),
        gltfmc_get_float(topLeft, width, height, i * 12 + 11),
        1.0);
}

float gltfmc_get_float_uv(ivec2 topLeft, int width, int height, int i) {
    vec4 value = gltfmc_get_vec4(topLeft, width, height, i);
    return (value.g * 65280.0 + value.b * 255.0) / 65535.0;
}

vec2 gltfmc_get_vec2(ivec2 topLeft, int width, int height, int i) {
    return vec2(
        gltfmc_get_float_uv(topLeft, width, height, i * 2),
        gltfmc_get_float_uv(topLeft, width, height, i * 2 + 1));
}

ivec4 gltfmc_get_ivec4(ivec2 topLeft, int width, int height, int i) {
    return ivec4(gltfmc_get_vec4(topLeft, width, height, i) * 255);
}

ivec2 gltfmc_get_ivec2(ivec4 marker) {
    return ivec2((marker.r << 8) + marker.g, (marker.b << 8) + marker.a);
}

#endif

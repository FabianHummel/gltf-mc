#ifndef GLTFMC_VERTEX_GLSL
#define GLTFMC_VERTEX_GLSL

#include <gltfmc:decode.glsl>

struct GltfmcVertexData {
    bool isModel;
    ivec4 marker;
    vec3 offset;
    vec3 normal;
    vec2 uv;
};

GltfmcVertexData gltfmc_vertex() {
    GltfmcVertexData result = GltfmcVertexData(false, ivec4(0), vec3(0.0), Normal, UV0);
    ivec2 uv = ivec2(UV0 * atlasSize);
    ivec4 header[7];

    header[0] = ivec4(texelFetch(Sampler0, uv, 0) * 255);
    ivec2 uvOffset = gltfmc_get_ivec2(header[0]);
    ivec2 topLeft = uv - uvOffset;
    result.marker = gltfmc_get_meta(topLeft, 0);

    if (result.marker.rgb != GLTFMC_MARKER_RGB) {
        return result;
    }

    result.isModel = true;

    for (int i = 1; i < 7; i++) {
        header[i] = gltfmc_get_meta(topLeft, i);
    }

    ivec2 textureSize = gltfmc_get_ivec2(header[1]);

    int uvHeight = (header[2].r << 8) + header[2].g;
    int viHeight = (header[2].b << 8) + header[2].a;
    int vpHeight = (header[3].r << 8) + header[3].g;
    int vtHeight = (header[3].b << 8) + header[3].a;
    int vnHeight = (header[4].r << 8) + header[4].g;
    int vjHeight = (header[4].b << 8) + header[4].a;
    int vwHeight = (header[5].r << 8) + header[5].g;
    int ibmHeight = (header[5].b << 8) + header[5].a;

    int numFrames = (header[6].r << 8) + header[6].g;
    int numBones = (header[6].b << 8) + header[6].a;

    int corner = gl_VertexIndex % 3;
    int id = ((uvOffset.y - 1) * textureSize.x + uvOffset.x) * 3 + corner;

    int dataY = 1 + uvHeight + textureSize.y;

    int index = gltfmc_get_int(topLeft, textureSize.x, dataY, id);
    dataY += viHeight;

    result.offset = gltfmc_get_vec3(topLeft, textureSize.x, dataY, index);
    dataY += vpHeight;

    result.uv = gltfmc_get_vec2(topLeft, textureSize.x, dataY, index);
    dataY += vtHeight;

    result.normal = gltfmc_get_vec3(topLeft, textureSize.x, dataY, index);
    dataY += vnHeight;

    ivec4 joint = gltfmc_get_ivec4(topLeft, textureSize.x, dataY, index);
    dataY += vjHeight;

    ivec4 weight = gltfmc_get_ivec4(topLeft, textureSize.x, dataY, index);
    dataY += vwHeight;

    mat4 ibm = gltfmc_get_mat4(topLeft, textureSize.x, dataY, index);
    dataY += vwHeight;

    float time = GameTime * 24000;
    ivec3 encoded = ivec3(round(Color * 255.));
    float timeOffset = ((encoded.r << 16) + (encoded.g << 8) + encoded.b) / 699.0506666667; // 2^24 / 24000
    int frame = int(time - timeOffset) % numFrames;
    float transition = fract(time);

    // if (numFrames > 1) {
    //     index = (index + frameOffset) % (frameOffset * numFrames);
    //     vec3 nextOffset = gltfmc_get_vec3(topLeft, textureSize.x, dataY + viHeight, index.x);
    //     vec3 nextNormal = gltfmc_get_vec3(topLeft, textureSize.x, dataY + viHeight + vpHeight + vtHeight, index.z);
    //     result.offset = mix(result.offset, nextOffset, transition);
    //     result.normal = mix(result.normal, nextNormal, transition);
    // }

    vec2 onePixel = 1. / atlasSize;
    result.uv = (vec2(topLeft.x, topLeft.y + 1 + uvHeight) + result.uv * textureSize) / atlasSize
            + vec2(onePixel.x * 0.0001 * corner, onePixel.y * 0.0001 * ((corner + 1) % 4));

    return result;
}

#endif

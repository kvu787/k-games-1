// Each triangle in its material's color, for the models that SimplePaint
// doesn't paint. It takes SimplePaint.hlsl's vertices and constant buffers,
// with float4 colors at b1, whose alpha isn't used.
//
// The colors are sRGB, and the target is a view that stores them as they are:
// an sRGB view would encode them a second time.
#ifndef UNLIT_COLOR_COUNT
#define UNLIT_COLOR_COUNT 1
#endif
#if UNLIT_COLOR_COUNT < 1
#error UNLIT_COLOR_COUNT must be positive
#endif
static const uint ColorCount = UNLIT_COLOR_COUNT;

#define UNLIT_ROOT_SIGNATURE \
    "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), " \
    "CBV(b0), " \
    "CBV(b1)"

cbuffer ObjectConstants : register(b0)
{
    float4 worldToClip[3];
    float4 normalToView[3];
};
cbuffer Colors : register(b1)
{
    float4 colors[ColorCount];
};

struct VertexInput
{
    float3 position : POSITION;
    float3 normal : NORMAL;
    uint materialIndex : MATERIAL;
};
struct PixelInput
{
    float4 position : SV_POSITION;
    nointerpolation uint materialIndex : MATERIAL;
};

[RootSignature(UNLIT_ROOT_SIGNATURE)]
PixelInput VSMain(VertexInput input)
{
    PixelInput output;
    const float4 p = float4(input.position, 1.0f);
    output.position = float4(dot(p, worldToClip[0]), dot(p, worldToClip[1]),
        dot(p, worldToClip[2]), 1.0f);
    output.materialIndex = input.materialIndex;
    return output;
}

float4 PSMain(PixelInput input) : SV_TARGET
{
    return float4(colors[input.materialIndex].rgb, 1.0f);
}

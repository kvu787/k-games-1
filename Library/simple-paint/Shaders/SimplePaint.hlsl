#include "SimplePaintCore.hlsli"

// How many materials the host binds at b1. Both entry points must be compiled
// with the same count.
#ifndef SIMPLE_PAINT_MATERIAL_COUNT
#define SIMPLE_PAINT_MATERIAL_COUNT 1
#endif
#if SIMPLE_PAINT_MATERIAL_COUNT < 1
#error SIMPLE_PAINT_MATERIAL_COUNT must be positive
#endif
static const uint MaterialCount = SIMPLE_PAINT_MATERIAL_COUNT;

// Embedded in the compiled vertex shader, so a host creates the root signature
// from the shader's bytes.
#define SIMPLE_PAINT_ROOT_SIGNATURE \
    "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), " \
    "CBV(b0), " \
    "CBV(b1)"

cbuffer ObjectConstants : register(b0)
{
    // Three columns of affine transforms; clip W is always one.
    float4 worldToClip[3];
    float4 normalToView[3];
};
cbuffer MaterialConstants : register(b1)
{
    SimplePaintMaterial paintMaterials[MaterialCount];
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
    // With multisampling, centroid evaluates the normal inside the triangle
    // instead of extrapolating it, so it stays in the cone that validate_mesh
    // checks.
    noperspective centroid float3 paintNormal : NORMAL;
    nointerpolation uint materialIndex : MATERIAL;
};

[RootSignature(SIMPLE_PAINT_ROOT_SIGNATURE)]
PixelInput VSMain(VertexInput input)
{
    PixelInput output;
    const float4 p = float4(input.position, 1.0f);
    output.position = float4(dot(p, worldToClip[0]), dot(p, worldToClip[1]),
        dot(p, worldToClip[2]), 1.0f);
    const float3 normal = float3(dot(input.normal, normalToView[0].xyz),
        dot(input.normal, normalToView[1].xyz), dot(input.normal, normalToView[2].xyz));
    output.paintNormal = SimplePaintRotateNormal(normal, paintMaterials[input.materialIndex]);
    output.materialIndex = input.materialIndex;
    return output;
}

float4 PSMain(PixelInput input) : SV_TARGET
{
    // Linear RGB, which the host encodes once for display.
    return float4(SimplePaintShade(input.paintNormal, paintMaterials[input.materialIndex]), 1.0f);
}

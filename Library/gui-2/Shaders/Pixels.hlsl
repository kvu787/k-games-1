// Draws the interface's quads of whole pixels of the art, without filtering or
// blending across pixels' edges. Colors are sRGB, and so is the output,
// premultiplied, for a view that stores colors as they are.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=4, b0)," \
    "SRV(t0)," \
    "DescriptorTable(SRV(t1), visibility=SHADER_VISIBILITY_PIXEL)"

// A quad's glyph when it's a rectangle of its color.
#define SOLID 0xFFFFFFFF

cbuffer Frame : register(b0) {
    // In the screen's pixels.
    float2 targetSize;
    // In the atlas, where the glyph of character c starts at c × glyphWidth.
    uint glyphWidth;
    // The screen's pixels across, and down, each of the art's.
    uint scale;
};

struct Quad {
    // The art's pixels that it covers: left and top in, right and bottom out.
    int4 area;
    // Its glyph's top left pixel, in the art's pixels.
    int2 origin;
    uint glyph;
    // Red, green, blue and alpha, a byte each, red lowest.
    uint color;
};

StructuredBuffer<Quad> quads : register(t0);
Texture2D<float> atlas : register(t1);

struct Varyings {
    float4 position : SV_Position;
    nointerpolation uint index : INDEX;
};

float4 unpack(uint color) {
    return float4(color & 0xFF, (color >> 8) & 0xFF, (color >> 16) & 0xFF, color >> 24) / 255.0;
}

[RootSignature(ROOT_SIGNATURE)]
Varyings VSMain(uint vertex : SV_VertexID, uint index : SV_InstanceID) {
    Quad quad = quads[index];
    float2 corner = float2((vertex & 1) ? quad.area.z : quad.area.x, (vertex & 2) ? quad.area.w : quad.area.y) * scale;
    Varyings output;
    output.position = float4(corner.x / targetSize.x * 2.0 - 1.0, 1.0 - corner.y / targetSize.y * 2.0, 0.0, 1.0);
    output.index = index;
    return output;
}

float4 PSMain(Varyings input) : SV_Target {
    Quad quad = quads[input.index];
    float4 color = unpack(quad.color);
    if (quad.glyph != SOLID) {
        // The screen's pixel is inside the glyph, so neither is negative.
        int2 pixel = int2(uint2(input.position.xy) / scale);
        uint2 texel = uint2(pixel - quad.origin);
        color.a *= atlas.Load(int3(quad.glyph * glyphWidth + texel.x, texel.y, 0));
    }
    return float4(color.rgb * color.a, color.a);
}

// Draws the interface's pixels: each glyph, and each rectangle, like the
// PerfBar's and its divider, is an instance of one quad, which covers whole
// pixels of the art, with integer corners. Each of the art's pixels is
// scale × scale of the screen's. A glyph's quad finds the glyph's pixel under
// each of the screen's pixels with integer math, so each pixel of a glyph is
// exactly one of the art's, and nothing is filtered or blended across
// pixels' edges. The pointer, which is antialiased, is drawn by
// Library/antialiasing.
//
// The quads are in a structured buffer, laid out like drawing/painter.rs'
// Quad. Their colors are sRGB, and so is what the shader outputs,
// premultiplied, for the frame's view that stores colors as they are.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=4, b0)," \
    "SRV(t0)," \
    "DescriptorTable(SRV(t1), visibility=SHADER_VISIBILITY_PIXEL)"

// A quad's glyph when it's a rectangle of its color.
#define SOLID 0xFFFFFFFF

cbuffer Frame : register(b0) {
    // The target's size in the screen's pixels.
    float2 targetSize;
    // A glyph's width in the atlas, where the glyph of character c starts at
    // c × glyphWidth.
    uint glyphWidth;
    // The screen's pixels across, and down, each of the art's.
    uint scale;
};

struct Quad {
    // The art's pixels that it covers: left and top in, right and bottom out.
    int4 area;
    // Where its glyph's top left pixel is, in the art's pixels.
    int2 origin;
    uint glyph;
    // Red, green, blue and alpha, a byte each, red lowest.
    uint color;
};

StructuredBuffer<Quad> quads : register(t0);
// Each glyph's coverage, the glyphs side by side in one row.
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
    // A strip of 4: top left, top right, bottom left, bottom right.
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
        // The art's pixel that the screen's is in: the screen's pixel's
        // center is at .5, and it's inside the area, which is inside the
        // glyph, so neither is negative.
        int2 pixel = int2(uint2(input.position.xy) / scale);
        uint2 texel = uint2(pixel - quad.origin);
        color.a *= atlas.Load(int3(quad.glyph * glyphWidth + texel.x, texel.y, 0));
    }
    return float4(color.rgb * color.a, color.a);
}

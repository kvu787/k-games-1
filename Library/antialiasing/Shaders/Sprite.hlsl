// The one quad is the screen's pixels that the sprite lies across, a column and
// a row more than the sprite has. Each of them shows up to four of the sprite's
// pixels, each by how much of it they cover.
//
// The texture's view gives linear colors, and transparent pixels are all zeros,
// like a Load from outside the texture, so the sum is premultiplied.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=8, b0)," \
    "DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL)"

cbuffer Placement : register(b0) {
    // In pixels.
    float2 targetSize;
    // The screen's pixel that the sprite's top left corner is in.
    int2 corner;
    // How far into that pixel the corner is, from 0 to 1.
    float2 into;
    int2 spriteSize;
};

Texture2D<float4> sprite : register(t0);

[RootSignature(ROOT_SIGNATURE)]
float4 VSMain(uint vertex : SV_VertexID) : SV_Position {
    // A strip of 4: top left, top right, bottom left, bottom right.
    float2 position = float2(corner) + float2(vertex & 1, vertex >> 1) * float2(spriteSize + 1);
    return float4(position.x / targetSize.x * 2.0 - 1.0, 1.0 - position.y / targetSize.y * 2.0, 0.0, 1.0);
}

float4 PSMain(float4 position : SV_Position) : SV_Target {
    // The sprite's pixel that starts in this one of the screen's.
    int2 own = int2(position.xy) - corner;
    // It covers this pixel from `into` on, and the ones to its left and above
    // it cover the rest.
    return sprite.Load(int3(own - int2(1, 1), 0)) * (into.x * into.y)
        + sprite.Load(int3(own - int2(0, 1), 0)) * ((1.0 - into.x) * into.y)
        + sprite.Load(int3(own - int2(1, 0), 0)) * (into.x * (1.0 - into.y))
        + sprite.Load(int3(own, 0)) * ((1.0 - into.x) * (1.0 - into.y));
}

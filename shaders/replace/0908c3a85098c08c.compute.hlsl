// 0908c3a85098c08c, compute: cloud density volume. One thread per voxel of a 3D
// texture, four channels per voxel: each samples only the maps and lookups its
// channel depends on, skipping dead half-volume channels.

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2];
};

SamplerState s0 : register(s0, space0);
SamplerState s1 : register(s1, space0);

ByteAddressBuffer t_tables : register(t252, space1);

static const float2 AROUND[4] = {
    float2( 1.0f,  1.0f),
    float2(-1.0f,  1.0f),
    float2(-1.0f, -1.0f),
    float2( 1.0f, -1.0f),
};

uint list_word(uint t, uint b) { return t_tables.Load(((t + b) >> 5u) << 2u); }

void open_cbv(uint e, out ByteAddressBuffer view, out uint at)
{
    bool placed = (e >> 31u) != 0u;
    ByteAddressBuffer r = ResourceDescriptorHeap[min(placed ? HEAP_VIEW_SLOT : e, NULL_SLOT)];
    view = r;
    at = placed ? (e << 4u) : 0u;
}

float2 around(int i, float radius, float2 texel, float2 uv)
{
    precise float2 p = mad(AROUND[i] * radius, texel, uv);
    return p;
}

float larger(Texture2D<float4> lut, float2 v, float h)
{
    float r = 0.0f;
    [branch]
    if (v.x > 0.0f || v.y > 0.0f)
        r = max(lut.SampleLevel(s1, float2(v.x, h), 0.0f).x, lut.SampleLevel(s1, float2(v.y, h), 0.0f).y);
    return r;
}

float4 looked_up(Texture2D<float4> lut, float v, float h)
{
    float4 r = 0.0f;
    [branch]
    if (v > 0.0f)
        r = lut.SampleLevel(s1, float2(v, h), 0.0f);
    return r;
}

[numthreads(4, 4, 4)]
void main(uint3 id : SV_DispatchThreadID)
{
    ByteAddressBuffer cb;
    uint at;
    open_cbv(list_word(ud[1].x, 3232u), cb, at);
    Texture2D<float4> map_a = ResourceDescriptorHeap[min(list_word(ud[1].x, 2176u), NULL_SLOT)];
    Texture2D<float4> map_b = ResourceDescriptorHeap[min(list_word(ud[1].x, 1888u), NULL_SLOT)];
    Texture2D<float4> lut = ResourceDescriptorHeap[min(list_word(ud[1].x, 1984u), NULL_SLOT)];
    RWTexture3D<float4> volume = ResourceDescriptorHeap[min(list_word(ud[1].y, 0u), NULL_SLOT)];

    precise float3 texel = 1.0f / float3(cb.Load3(at + 2276u));
    precise float3 uvw = (float3(id) + 0.5f) * texel;
    float2 lean = asfloat(cb.Load2(at + 2840u));
    float h = uvw.z;
    precise float2 uv = mad(lean, h, uvw.xy);

    float4 a = saturate(map_a.SampleLevel(s0, uv, 0.0f));
    float c0 = larger(lut, a.xy, h);
    float c1 = looked_up(lut, a.z, h).z;
    float c2 = 0.0f;
    float c3 = 0.0f;

    float r0 = asfloat(cb.Load(at + 3012u));
    [branch]
    if (!(r0 <= 0.0f))
    {
        [unroll]
        for (int i = 0; i < 4; ++i)
            c0 += larger(lut, saturate(map_a.SampleLevel(s0, around(i, r0, texel.xy, uv), 0.0f).xy), h);
        c0 *= 0.2f;
    }

    float r1 = asfloat(cb.Load(at + 3124u));
    [branch]
    if (!(r1 <= 0.0f))
    {
        [unroll]
        for (int i = 0; i < 4; ++i)
            c1 += looked_up(lut, saturate(map_a.SampleLevel(s0, around(i, r1, texel.xy, uv), 0.0f).z), h).z;
        c1 *= 0.2f;
    }

    [branch]
    if (h < 0.5f)
    {
        c2 = looked_up(lut, a.w, h).w;
        float r2 = asfloat(cb.Load(at + 3236u));
        [branch]
        if (!(r2 <= 0.0f))
        {
            [unroll]
            for (int i = 0; i < 4; ++i)
                c2 += looked_up(lut, saturate(map_a.SampleLevel(s0, around(i, r2, texel.xy, uv), 0.0f).w), h).w;
            c2 *= 0.2f;
        }
    }
    else
    {
        c3 = looked_up(lut, saturate(map_b.SampleLevel(s0, uv, 0.0f).x), h).w;
        float r3 = asfloat(cb.Load(at + 3348u));
        [branch]
        if (!(r3 <= 0.0f))
        {
            [unroll]
            for (int i = 0; i < 4; ++i)
                c3 += looked_up(lut, saturate(map_b.SampleLevel(s0, around(i, r3, texel.xy, uv), 0.0f).x), h).w;
            c3 *= 0.2f;
        }
    }

    volume[id] = float4(c0, c1, c2, c3);
}

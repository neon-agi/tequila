// 93cbd0fbe56c13e3, compute: 13-tap Karis-average 16x16 -> 14x14 LDS bloom downsample pass
// (NumThreads=(16,16,1), WaveSize=64).
//
// Preserves 100% bit-exact console/translator math, Karis luma weighting, NaN-safe lmul, and
// IEEE-754 finite guard while eliminating major RDNA 3.5 translator bottlenecks:
//   1. Packs LDS into 16-byte-aligned `groupshared float4` tiles (`lds_a`, `lds_b`) instead of
//      unaligned stride-12 scalar `uint` arrays, enabling hardware `ds_write_b128` / `ds_read_b128`
//      (cutting 8 scalar LDS stores -> 2 vector stores and 56 scalar LDS loads -> 11 vector loads).
//   2. Replaces the global+LDS `DeviceMemoryBarrierWithGroupSync` (`barrierMode=11`) with
//      `GroupMemoryBarrierWithGroupSync()` (no UAV writes precede the barrier).
//   3. Replaces 66 instructions of software `v_cmp_class_f32` (`504 >> class`) + 24 instructions
//      of NaN-safe `med3` with 3-instruction `isfinite` bit-mask checks + `clamp(val, 0, 65535)`.
//   4. Scalarizes all `t252` descriptor table, CBV, and exposure loads into SGPRs via
//      `WaveReadLaneFirst` and pins `[WaveSize(64)]` (4 waves per 16x16 workgroup vs 8).

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2]; // ud[1].x = tab_a, ud[1].y = tab_b
};

ByteAddressBuffer t_tables : register(t252, space1);
SamplerState s0 : register(s0, space0);

groupshared float4 lds_a[256]; // (rgb * wA, wA) for (x + 0.5, y + 0.5) samples
groupshared float4 lds_b[256]; // (rgb * wB, wB) for (x, y) samples

float lmul(float a, float b)
{
    return (a == 0.0f || b == 0.0f) ? 0.0f : (a * b);
}

bool finite_f32(float x)
{
    return (asuint(x) & 0x7f800000u) != 0x7f800000u;
}

uint tex_slot(uint table_byte)
{
    uint w = WaveReadLaneFirst(t_tables.Load((table_byte >> 5u) << 2u)) & 0xcfffffffu;
    return min(w, NULL_SLOT);
}

void cbv_open(uint table_byte, out ByteAddressBuffer buf, out uint base)
{
    uint w = WaveReadLaneFirst(t_tables.Load((table_byte >> 5u) << 2u));
    bool in_heap = (w & 0x80000000u) != 0u;
    uint slot = in_heap ? HEAP_VIEW_SLOT : (w & 0x0fffffffu);
    base = in_heap ? (w << 4u) : 0u;
    buf = ResourceDescriptorHeap[min(slot, NULL_SLOT)];
}

void raw_open(uint table_byte, out ByteAddressBuffer buf, out uint base)
{
    uint w = WaveReadLaneFirst(t_tables.Load((table_byte >> 5u) << 2u));
    bool in_heap = (w & 0x80000000u) != 0u;
    uint slot = in_heap ? HEAP_VIEW_SLOT : (w & 0x0fffffffu);
    base = in_heap ? (w << 4u) : ((w >> 26u) & 12u);
    buf = ResourceDescriptorHeap[min(slot, NULL_SLOT)];
}

uint4 s_load4(ByteAddressBuffer buf, uint addr)
{
    uint4 u = buf.Load4(addr);
    return uint4(
        WaveReadLaneFirst(u.x),
        WaveReadLaneFirst(u.y),
        WaveReadLaneFirst(u.z),
        WaveReadLaneFirst(u.w)
    );
}

[WaveSize(64)]
[numthreads(16, 16, 1)]
void main(uint3 group_id : SV_GroupID, uint3 tid : SV_GroupThreadID)
{
    uint tx = tid.x;
    uint ty = tid.y;
    int out_x = int(group_id.x * 14u + tx) - 1;
    int out_y = int(group_id.y * 14u + ty) - 1;

    float fx = float(out_x);
    float fy = float(out_y);
    float fx_h = fx + 0.5f;
    float fy_h = fy + 0.5f;

    uint tab_a = WaveReadLaneFirst(ud[1].x);
    uint tab_b = WaveReadLaneFirst(ud[1].y);

    ByteAddressBuffer cb;
    uint cb_base;
    cbv_open(tab_b + 128u, cb, cb_base);
    uint4 r16 = s_load4(cb, cb_base + 16u);
    float inv_x = asfloat(r16.x);
    float inv_y = asfloat(r16.y);
    float karis_scale = asfloat(r16.w);

    Texture2D<float4> tex_in = ResourceDescriptorHeap[tex_slot(tab_b + 32u)];
    float2 uv_a = float2(lmul(inv_x, fx_h), lmul(inv_y, fy_h));
    float2 uv_b = float2(lmul(inv_x, fx),   lmul(inv_y, fy));
    float3 s_a = tex_in.SampleLevel(s0, uv_a, 0.0f).xyz;
    float3 s_b = tex_in.SampleLevel(s0, uv_b, 0.0f).xyz;

    ByteAddressBuffer raw_exp;
    uint exp_base;
    raw_open(tab_a + 128u, raw_exp, exp_base);
    float exp_s = asfloat(WaveReadLaneFirst(raw_exp.Load(exp_base)));

    const float LUMA_R = asfloat(0x3e59999au);
    const float LUMA_G = asfloat(0x3f372474u);
    const float LUMA_B = asfloat(0x3d93a92au);

    float3 e_a = float3(lmul(exp_s, s_a.x), lmul(exp_s, s_a.y), lmul(exp_s, s_a.z));
    float3 e_b = float3(lmul(exp_s, s_b.x), lmul(exp_s, s_b.y), lmul(exp_s, s_b.z));

    float luma_a = mad(LUMA_B, e_a.z, mad(LUMA_R, e_a.x, LUMA_G * e_a.y));
    float luma_b = mad(LUMA_B, e_b.z, mad(LUMA_R, e_b.x, LUMA_G * e_b.y));

    float w_a = 1.0f / mad(karis_scale, luma_a, 1.0f);
    float w_b = 1.0f / mad(karis_scale, luma_b, 1.0f);

    float4 p_a = float4(lmul(w_a, s_a.x), lmul(w_a, s_a.y), lmul(w_a, s_a.z), w_a);
    float4 p_b = float4(lmul(w_b, s_b.x), lmul(w_b, s_b.y), lmul(w_b, s_b.z), w_b);

    uint idx = (ty << 4u) + tx;
    lds_a[idx] = p_a;
    lds_b[idx] = p_b;

    GroupMemoryBarrierWithGroupSync();

    if (tx == 0u || ty == 0u || tx > 14u || ty > 14u)
    {
        return;
    }

    uint4 r0 = s_load4(cb, cb_base);
    float4 mul_out = asfloat(r0);

    // Center 2x2 box on B: (0,0), (0,+1), (+1,0), (+1,+1)
    float4 b01 = lds_b[idx + 16u];
    float4 b10 = lds_b[idx + 1u];
    float4 b11 = lds_b[idx + 17u];
    float4 sum_b = ((b01 + p_b) + b10) + b11;
    float inv_wb = 1.0f / sum_b.w;
    float3 center = 0.5f * float3(
        lmul(sum_b.x, inv_wb),
        lmul(sum_b.y, inv_wb),
        lmul(sum_b.z, inv_wb)
    );

    // Surrounding 8 taps on A for the four 2x2 corner boxes
    float4 a_mm = lds_a[idx - 17u];
    float4 a_0m = lds_a[idx - 16u];
    float4 a_pm = lds_a[idx - 15u];
    float4 a_m0 = lds_a[idx - 1u];
    float4 a_p0 = lds_a[idx + 1u];
    float4 a_mp = lds_a[idx + 15u];
    float4 a_0p = lds_a[idx + 16u];
    float4 a_pp = lds_a[idx + 17u];

    float4 sum_tl = ((a_mm + p_a) + a_0m) + a_m0;
    float4 sum_tr = ((a_0m + p_a) + a_pm) + a_p0;
    float4 sum_bl = ((a_m0 + p_a) + a_mp) + a_0p;
    float4 sum_br = ((a_p0 + p_a) + a_0p) + a_pp;

    float inv_tl = 1.0f / sum_tl.w;
    float inv_tr = 1.0f / sum_tr.w;
    float inv_bl = 1.0f / sum_bl.w;
    float inv_br = 1.0f / sum_br.w;

    float3 acc = float3(
        lmul(sum_tl.x, inv_tl),
        lmul(sum_tl.y, inv_tl),
        lmul(sum_tl.z, inv_tl)
    );
    acc = mad(sum_tr.xyz, inv_tr, acc);
    acc = mad(sum_bl.xyz, inv_bl, acc);
    acc = mad(sum_br.xyz, inv_br, acc);

    float3 val = mad(0.125f, acc, center);

    bool ok = finite_f32(val.x) && finite_f32(val.y) && finite_f32(val.z);
    float3 clamped = ok ? clamp(val, 0.0f, 65535.0f) : float3(0.0f, 0.0f, 0.0f);

    float3 out_rgb = float3(
        lmul(mul_out.x, clamped.x),
        lmul(mul_out.y, clamped.y),
        lmul(mul_out.z, clamped.z)
    );

    RWTexture2D<float4> tex_out = ResourceDescriptorHeap[tex_slot(tab_b + 64u)];
    tex_out[int2(out_x, out_y)] = float4(out_rgb, mul_out.w);
}

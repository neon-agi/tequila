// 456f02b52910aabc, pixel: full-screen 3840x2160 Depth-of-Field / bokeh bicubic B-spline pass
// (paired with vertex program e732a8b4bea4c0dd; single PSO: BlendEnable=true, Src=SRC_ALPHA,
// Dst=INV_SRC_ALPHA, Op=ADD, WriteMask=0x7 RGB, R16G16B16A16_FLOAT, DepthEnable=false).
//
// Preserves 100% of the console/translator NaN-safe legacy_mul, med3, and descriptor clamping
// semantics while eliminating redundant 4K texture fetches and CBV loads whenever blend alpha
// (`v401`) is 0 — returning `float4(0,0,0,0)` rather than `discard` so RDNA 3.5 keeps
// `DB_SHADER_CONTROL.KILL_ENABLE = 0` and uses RB+ hardware zero-alpha destination-read skip:
//   1. Exact mask early-out: for any finite `v64 = v22 - 1` in `[-0.5, 0.5]`, `abs(v394) >= 0`
//      implies `min(v64, abs(v394))` is in `[-0.5, 0.5]`, so `v401` is identically `0` regardless
//      of depth or CBVs — return `float4(0,0,0,0)` immediately after `tex_mask`, before `raw_b0`,
//      `cb1`, or `tex_depth`.
//   2. Exact post-CoC early-out: whenever `!(v401 > 0)`, return `float4(0,0,0,0)` before `cb2`,
//      `raw_a192`, blue-noise buffer, and 4 bicubic `tex_blur` taps.
//   3. `keep-translation-views`: decodes packed 2-bit raw-view shift directly from `t252` bits
//      28..29 and scalarizes all uniform table/CBV reads via `WaveReadLaneFirst`.

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[3]; // ud[2].x = table A (slot 0), ud[2].y = table B (slot 1)
};

ByteAddressBuffer t_tables : register(t252, space1);

SamplerState s0 : register(s0, space0);
SamplerState s1 : register(s1, space0);
SamplerState s2 : register(s2, space0);

struct PSInput
{
    noperspective float4 pos : SV_Position;
    linear float2 uv : TEXCOORD0;
};

float lmul(float a, float b)
{
    return (a == 0.0f || b == 0.0f) ? 0.0f : (a * b);
}

float med3_clamp(float x, float lo, float hi)
{
    bool is_nan = (asuint(x) & 0x7fffffffu) > 0x7f800000u;
    return is_nan ? lo : max(lo, min(x, hi));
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

float4 main(PSInput inp) : SV_Target0
{
    float uv_x = inp.uv.x;
    float uv_y = inp.uv.y;
    uint tab_a = WaveReadLaneFirst(ud[2].x);
    uint tab_b = WaveReadLaneFirst(ud[2].y);

    Texture2D<float4> tex_mask = ResourceDescriptorHeap[tex_slot(tab_b + 96u)];
    float v22 = tex_mask.SampleLevel(s0, float2(uv_x, uv_y), 0.0f).x;
    float v64 = v22 - 1.0f;

    [branch]
    if (v64 >= -0.5f && v64 <= 0.5f)
    {
        return float4(0.0f, 0.0f, 0.0f, 0.0f);
    }

    ByteAddressBuffer raw_b0;
    uint base_b0;
    raw_open(tab_b, raw_b0, base_b0);
    uint3 b0_u = raw_b0.Load3(base_b0 + 4u);
    float v60 = asfloat(WaveReadLaneFirst(b0_u.x));
    float v83 = asfloat(WaveReadLaneFirst(b0_u.y));
    float v61 = asfloat(WaveReadLaneFirst(b0_u.z));

    bool v62 = (v60 >= v61);
    bool v63 = (v60 < v61);

    float v394 = 0.0f;
    float v401 = 0.0f;
    bool v182 = false;
    float v205 = 0.0f;
    float v226 = 0.0f;
    float v230 = 0.0f;

    [branch]
    if (v62)
    {
        float v396 = min(v64, 0.0f);
        float v399 = saturate(abs(v396) - 0.5f);
        v401 = saturate(v399 + v399);
        [branch]
        if (!(v401 > 0.0f))
        {
            return float4(0.0f, 0.0f, 0.0f, 0.0f);
        }
    }
    else
    {
        ByteAddressBuffer cb1;
        uint base_cb1;
        cbv_open(tab_b + 192u, cb1, base_cb1);

        uint4 r0 = s_load4(cb1, base_cb1);
        uint4 r80 = s_load4(cb1, base_cb1 + 80u);
        uint4 r144 = s_load4(cb1, base_cb1 + 144u);
        uint4 r160 = s_load4(cb1, base_cb1 + 160u);
        uint4 r176 = s_load4(cb1, base_cb1 + 176u);
        uint4 r208 = s_load4(cb1, base_cb1 + 208u);
        uint4 r224 = s_load4(cb1, base_cb1 + 224u);
        uint4 r240 = s_load4(cb1, base_cb1 + 240u);

        float v184 = asfloat(r0.z);
        float v183 = asfloat(r0.w);
        float v192 = asfloat(r80.x);
        float v191 = asfloat(r80.y);
        float v199 = asfloat(r80.z);
        float v200 = asfloat(r80.w);
        float v198 = asfloat(r144.x);
        v205 = asfloat(r144.y);
        float v84 = asfloat(r160.z);
        float v213 = asfloat(r176.y);
        float v211 = asfloat(r208.w);
        v182 = (r224.z == 0u);
        v230 = asfloat(r240.w);

        float v89 = lmul(v83, v84);
        float v93 = 1.0f / (v61 - v60);
        float v98 = lmul(v60, v93);
        float v102 = lmul(v60, v83);
        float v106 = lmul(v102, v93);
        float v110 = lmul(v84, v106);
        float v119 = med3_clamp(v110, -1.0f, 1.0f);
        float v221 = lmul(v211, v119);
        v226 = lmul(v213, v221 * 0.5f);

        float v193 = v191 - v192;
        float v201 = v200 - v199;
        bool v216 = (v198 <= 0.0f) && (v205 <= 0.0f);

        Texture2D<float4> tex_depth = ResourceDescriptorHeap[tex_slot(tab_b + 160u)];
        float v233 = tex_depth.SampleLevel(s1, float2(uv_x, uv_y), 0.0f).x;
        float v236 = 1.0f / (v183 + (1.0f - v233));
        float v240 = lmul(v184, v236);

        float v384;
        if (!v182)
        {
            float v196 = 1.0f / v193;
            float v203 = 1.0f / v201;
            if (v191 > v240)
            {
                float v249 = saturate(lmul(v240 - v192, v196));
                float v253 = mad(v249 * v249, -2.0f * v249 + 3.0f, -1.0f);
                v384 = lmul(v198, v253);
            }
            else if (v199 < v240)
            {
                float v269 = saturate(lmul(v240 - v199, v203));
                float v275 = lmul(v205, v269 * v269);
                v384 = lmul(v275, -2.0f * v269 + 3.0f);
            }
            else
            {
                v384 = 0.0f;
            }
        }
        else
        {
            float v283 = 1000.0f * v240;
            float v284 = mad(1000.0f, v240, -v61);
            float v290 = lmul(v284, 1.0f / v283);
            float v294 = lmul(v89, v290);
            float v298 = lmul(v294, v98);
            float v307 = med3_clamp(v298, -1.0f, 1.0f);
            float v311 = lmul(v211, v307);
            float v316 = lmul(v213, v311 * 0.5f);

            if (v216)
            {
                v384 = v316;
            }
            else if (v191 > v240)
            {
                float v330 = saturate(lmul(v240 - v192, 1.0f / v193));
                float v337 = mad(v330 * v330, -2.0f * v330 + 3.0f, -1.0f);
                float v342 = lmul(v198, v337);
                v384 = min(v316, v342);
            }
            else if (v199 < v240)
            {
                float v359 = saturate(lmul(v240 - v199, 1.0f / v201));
                float v369 = lmul(v205, v359 * v359);
                float v375 = lmul(v369, -2.0f * v359 + 3.0f);
                v384 = max(v316, v375);
            }
            else
            {
                v384 = v316;
            }
        }

        v394 = med3_clamp(v384, -23.0f, 23.0f);
        float v396 = min(v64, abs(v394));
        float v399 = saturate(abs(v396) - 0.5f);
        v401 = saturate(v399 + v399);
        [branch]
        if (!(v401 > 0.0f))
        {
            return float4(0.0f, 0.0f, 0.0f, 0.0f);
        }
    }

    float v418 = 0.0f;
    if (v63)
    {
        v418 = med3_clamp(v182 ? v226 : v205, -23.0f, 23.0f);
    }

    ByteAddressBuffer cb2;
    uint base_cb2;
    cbv_open(tab_b + 224u, cb2, base_cb2);
    uint4 c2_0 = s_load4(cb2, base_cb2);
    uint4 c2_16 = s_load4(cb2, base_cb2 + 16u);
    uint4 c2_32 = s_load4(cb2, base_cb2 + 32u);

    float v433 = saturate((abs(v418) - 8.0f) * asfloat(0x3d888889u));

    ByteAddressBuffer raw_a192;
    uint base_a192;
    raw_open(tab_a + 192u, raw_a192, base_a192);
    uint v436 = WaveReadLaneFirst(raw_a192.Load(base_a192 + 1520u));

    float v434 = float(c2_32.w);
    float v437 = float(c2_32.z);
    int v444 = int(lmul(v434, uv_y));
    int v445 = int(lmul(v437, uv_x));
    uint v452 = (uint(v445) & 127u) | ((uint(v444) << 7u) & 16256u) | ((v436 << 14u) & 114688u);

    Buffer<float4> buf_noise = ResourceDescriptorHeap[tex_slot(tab_a + 256u)];
    uint v455 = asuint(buf_noise.Load(int(v452)).x);

    float v458 = lmul(v230, v433);
    float v464 = lmul(asfloat(c2_16.w), v458);
    float v469 = lmul(asfloat(c2_16.z), v458);

    float v477 = mad(0.00390625f, float((v455 >> 8u) & 255u) + 0.5f, -0.5f);
    float v478 = mad(0.00390625f, float(v455 & 255u) + 0.5f, -0.5f);

    float v479 = mad(v464, v477, uv_y);
    float v480 = mad(v469, v478, uv_x);

    float v481 = asfloat(c2_0.w);
    float v483 = asfloat(c2_0.z);
    float v485 = floor(mad(v479, v481, -0.5f));
    float v486 = floor(mad(v480, v483, -0.5f));

    float v489 = mad(v481, v479, -0.5f - v485);
    float v490 = mad(v483, v480, -0.5f - v486);
    float v491 = 1.0f - v489;
    float v492 = 1.0f - v490;

    float v493 = v490 * v490;
    float v494 = v489 * v489;
    float v495 = v491 * v491;
    float v496 = v492 * v492;

    float v501 = lmul(v493, v490);
    float v506 = lmul(v494, v489);
    float v507 = mad(-6.0f, v494, 4.0f);
    float v508 = mad(-6.0f, v493, 4.0f);
    float v513 = lmul(v495, v491);
    float v518 = lmul(v496, v492);

    const float ONE_SIXTH = asfloat(0x3e2aaaabu);
    const float NEG_ONE_SIXTH = asfloat(0xbe2aaaabu);

    float v519 = ONE_SIXTH * v506;
    float v520 = mad(3.0f, v506, v507);
    float v521 = mad(3.0f, v501, v508);
    float v522 = mad(NEG_ONE_SIXTH, v513, 1.0f);
    float v523 = mad(NEG_ONE_SIXTH, v518, 1.0f);
    float v524 = ONE_SIXTH * v520;
    float v525 = ONE_SIXTH * v521;
    float v526 = mad(NEG_ONE_SIXTH, v520, v522);
    float v527 = mad(v495, v491, v520);
    float v528 = mad(NEG_ONE_SIXTH, v521, v523);
    float v529 = mad(v496, v492, v521);

    float v532 = ONE_SIXTH * v527;
    float v534 = ONE_SIXTH * v529;
    float v538 = ONE_SIXTH * v501;

    float v540 = mad(v519, 1.0f / v526, v485 + 1.5f);
    float v542 = mad(v538, 1.0f / v528, v486 + 1.5f);
    float v549 = mad(v525, 1.0f / v534, v486 - 0.5f);
    float v556 = mad(v524, 1.0f / v532, v485 - 0.5f);

    float v543 = asfloat(c2_0.y);
    float v550 = asfloat(c2_0.x);

    float v548 = lmul(v543, v540);
    float v555 = lmul(v550, v542);
    float v560 = lmul(v550, v549);
    float v564 = lmul(v543, v556);

    Texture2D<float4> tex_blur = ResourceDescriptorHeap[tex_slot(tab_b + 64u)];
    float3 s00 = tex_blur.SampleLevel(s2, float2(v560, v564), 0.0f).xyz;
    float3 s01 = tex_blur.SampleLevel(s2, float2(v560, v548), 0.0f).xyz;
    float3 s10 = tex_blur.SampleLevel(s2, float2(v555, v564), 0.0f).xyz;
    float3 s11 = tex_blur.SampleLevel(s2, float2(v555, v548), 0.0f).xyz;

    float v585 = lmul(v534, s00.x);
    float v589 = lmul(v534, s00.y);
    float v593 = lmul(v534, s00.z);
    float v598 = mad(s10.x, v528, v585);
    float v604 = mad(s10.y, v528, v589);
    float v603 = mad(s10.z, v528, v593);

    float v608 = lmul(s01.x, v534);
    float v597 = lmul(s01.y, v534);
    float v602 = lmul(s01.z, v534);
    float v620 = mad(s11.x, v528, v608);
    float v609 = mad(s11.y, v528, v597);
    float v610 = mad(s11.z, v528, v602);

    float out_r = mad(v620, v526, lmul(v598, v532));
    float out_g = mad(v609, v526, lmul(v604, v532));
    float out_b = mad(v610, v526, lmul(v603, v532));

    return float4(out_r, out_g, out_b, v401);
}

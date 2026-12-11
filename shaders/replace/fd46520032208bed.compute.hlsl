// fd46520032208bed, compute: 64x64 tile auto-exposure log-luminance 32-bin histogram pass
// (NumThreads=(64,1,1), WaveSize=64, single compute PSO).
//
// Preserves 100% bit-exact console/translator math, LDS reduction order, NaN-safe lmul, and
// WaveSize(64) wave-synchronous execution while hoisting loop-invariant work out of the 64x
// (8x8) inner pixel loop:
//   1. Hoists `tex0.Load(int3(2,0,0))` and `tex0.Load(int3(3,0,0))` + all 72 vignette corner-grid
//      matrix instructions out of the 64-iteration inner loop into wave-uniform scalar setup (1x
//      in SGPRs instead of 64x in VGPRs).
//   2. Hoists Y-axis bilinear corner interpolations into the 8-iteration outer Y loop (8x vs 64x).
//   3. Hoists `raw_exp.Load(base_exp)` exposure scalar out of the 64-iteration inner loop (1x in
//      SGPRs instead of 64x).
//   4. Evaluates only the active branch of the piecewise `exp2` elliptical vignette falloff and
//      scalarizes all uniform `t252` / CBV loads via `WaveReadLaneFirst`.

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2]; // ud[1].x = tab_a, ud[1].y = tab_b
};

ByteAddressBuffer t_tables : register(t252, space1);
SamplerState s0 : register(s0, space0);

groupshared uint lds[2048];

float lmul(float a, float b)
{
    return (a == 0.0f || b == 0.0f) ? 0.0f : (a * b);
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

float3 s_tex_load3(Texture2D<float4> tex, int2 coord)
{
    float4 v = tex.Load(int3(coord, 0));
    return float3(
        WaveReadLaneFirst(v.x),
        WaveReadLaneFirst(v.y),
        WaveReadLaneFirst(v.z)
    );
}

float falloff_curve(float d)
{
    float t = max(0.0f, d);
    if (1.0f > t)
    {
        return 1.0f - exp2(-10.0f * t);
    }
    float tail = ((t - 1.0f) > 0.0f) ? exp2(10.0f * (t - 2.0f)) : 0.0f;
    return asfloat(0x3f7f8034u) + tail;
}

void accum_bin(uint packed_word, float v329, float v332, float v674, inout float acc_w, inout float acc_v)
{
    float lo_f = float(packed_word & 0xffffu);
    float hi_f = float(packed_word >> 16u);
    float lo = 0.001953125f * lo_f;
    float hi = 0.001953125f * hi_f;
    acc_w = mad(0.001953125f, lo_f, acc_w);
    float term = mad(lmul(lo, v329), v332, hi);
    acc_v = mad(term, v674, acc_v);
}

[WaveSize(64)]
[numthreads(64, 1, 1)]
void main(uint3 group_id : SV_GroupID, uint gid : SV_GroupIndex)
{
    uint tx = gid & 7u;
    uint ty = (gid >> 3u) & 7u;
    uint base_x = (group_id.x << 6u) + tx;
    uint base_y = (group_id.y << 6u) + ty;

    uint lds_base = (ty + (tx << 3u)) << 5u;
    [unroll]
    for (uint z = 0u; z < 32u; ++z)
    {
        lds[lds_base + z] = 0u;
    }

    uint tab_a = WaveReadLaneFirst(ud[1].x);
    uint tab_b = WaveReadLaneFirst(ud[1].y);

    Texture2D<float4> tex0 = ResourceDescriptorHeap[tex_slot(tab_b)];
    float3 t4 = s_tex_load3(tex0, int2(4, 0));
    float v62 = t4.y;
    float v63 = t4.z;

    ByteAddressBuffer cb88;
    uint base_cb;
    cbv_open(tab_b + 128u, cb88, base_cb);

    uint4 r0   = s_load4(cb88, base_cb + 0u);
    uint4 r16  = s_load4(cb88, base_cb + 16u);
    uint4 r32  = s_load4(cb88, base_cb + 32u);
    uint4 r48  = s_load4(cb88, base_cb + 48u);
    uint4 r64  = s_load4(cb88, base_cb + 64u);
    uint4 r80  = s_load4(cb88, base_cb + 80u);
    uint4 r96  = s_load4(cb88, base_cb + 96u);
    uint4 r112 = s_load4(cb88, base_cb + 112u);
    uint4 r128 = s_load4(cb88, base_cb + 128u);
    uint4 r144 = s_load4(cb88, base_cb + 144u);
    uint4 r160 = s_load4(cb88, base_cb + 160u);
    uint4 r176 = s_load4(cb88, base_cb + 176u);
    uint4 r192 = s_load4(cb88, base_cb + 192u);
    uint4 r208 = s_load4(cb88, base_cb + 208u);
    uint4 r224 = s_load4(cb88, base_cb + 224u);
    uint4 r240 = s_load4(cb88, base_cb + 240u);

    bool v224 = (r0.x != 0u);
    bool v225 = (r32.w != 0u);

    const float EPS = asfloat(0x322bcc77u);
    float v226 = EPS + v62;
    float v227 = EPS + v63;
    float v328 = log2(v227);
    float v329 = log2(v226);
    float v331 = max(EPS, v328 - v329);
    float v332 = 1.0f / v331;
    bool v333 = (v332 == 0.0f);

    float v238 = asfloat(r240.x);
    float v229 = asfloat(r240.y);
    uint width = r240.z;
    uint height = r240.w;

    float v231 = -asfloat(r96.w);
    float v233 = -asfloat(r16.y);
    float v234 = asfloat(r128.y);
    float v236 = asfloat(r128.x);
    float v237 = asfloat(r80.w);
    float v240 = -asfloat(r176.x);
    float v241 = asfloat(r112.w);

    float v253 = asfloat(r192.y);
    float v254 = asfloat(r192.z);
    float v256 = asfloat(r192.x);
    float v257 = asfloat(r160.x);
    float v258 = asfloat(r144.x);
    float v259 = asfloat(r112.x);
    float v260 = asfloat(r112.y);
    float v261 = asfloat(r112.z);
    float v262 = asfloat(r128.z);
    float v263 = asfloat(r80.x);
    float v264 = asfloat(r80.y);
    float v265 = asfloat(r80.z);
    float v266 = asfloat(r128.w);
    float v267 = asfloat(r96.x);
    float v268 = asfloat(r96.y);
    float v269 = asfloat(r96.z);
    float v270 = asfloat(r192.w);
    float v271 = asfloat(r144.z);
    float v272 = asfloat(r144.y);
    float v273 = asfloat(r208.y);
    float v274 = asfloat(r176.y);
    float v275 = asfloat(r144.w);
    float v276 = asfloat(r176.z);
    float v277 = asfloat(r176.w);
    float v278 = asfloat(r224.x);
    float v279 = asfloat(r208.x);
    float v280 = asfloat(r160.y);
    float v281 = asfloat(r160.z);
    float v282 = asfloat(r160.w);
    float v283 = asfloat(r208.z);
    float v284 = asfloat(r208.w);

    float v285 = asfloat(r16.x);
    float v286 = asfloat(r48.y);
    float v288 = asfloat(r48.x);
    float v290 = asfloat(r48.w);
    float v291 = asfloat(r48.z);
    float v292 = asfloat(r16.w);
    float v294 = asfloat(r16.z);
    float v297 = -asfloat(r64.x);
    float v298 = asfloat(r64.w);
    float v300 = asfloat(r32.w);
    float v311 = asfloat(r0.y);
    float v312 = asfloat(r0.x);

    // Hoisted out of the 64x inner loop (1x scalar load + matrix build instead of 64x per thread):
    float3 t2 = s_tex_load3(tex0, int2(2, 0));
    float3 t3 = s_tex_load3(tex0, int2(3, 0));

    float v410 = max(v278, mad(v262, t2.x, v263));
    float v411 = max(v278, mad(v258, t2.z, v259));
    float v412 = max(v278, mad(v262, t2.x, v264));
    float v413 = max(v278, mad(v258, t2.z, v260));
    float v414 = max(v278, mad(v262, t2.x, v265));
    float v415 = max(v278, mad(v258, t2.z, v261));

    float v419 = max(v278, mad(v266, t2.y, v267));
    float v421 = max(v278, mad(v266, t2.y, v268));
    float v423 = max(v278, mad(v266, t2.y, v269));

    float v425 = max(v278, mad(v270, t3.x, v272));
    float v426 = max(v278, mad(v273, t3.z, v274));
    float v427 = max(v278, mad(v270, t3.x, v271));
    float v428 = max(v278, mad(v273, t3.z, v276));
    float v429 = max(v278, mad(v270, t3.x, v275));
    float v430 = max(v278, mad(v273, t3.z, v277));

    float v437 = max(v278, mad(v279, t3.y, v280));
    float v439 = max(v278, mad(v279, t3.y, v281));
    float v441 = max(v278, mad(v279, t3.y, v282));

    float v443 = mad(v283, mad(v411 + v410, 0.5f, -v419), v419);
    float v444 = mad(v283, mad(v413 + v412, 0.5f, -v421), v421);
    float v451 = mad(v283, mad(v415 + v414, 0.5f, -v423), v423);

    float v453 = mad(v284, mad(v426 + v425, 0.5f, -v437), v437);
    float v454 = mad(v284, mad(v428 + v427, 0.5f, -v439), v439);
    float v455 = mad(v284, mad(v430 + v429, 0.5f, -v441), v441);

    float v452 = v443 - v410;
    float v456 = v444 - v412;
    float v457 = v451 - v414;
    float v458 = v411 - v443;
    float v459 = v413 - v444;
    float v460 = v415 - v451;

    float v461 = v453 - v425;
    float v462 = v454 - v427;
    float v463 = v455 - v429;
    float v464 = v426 - v453;
    float v465 = v428 - v454;
    float v466 = v430 - v455;

    Texture2D<float4> tex_scene = ResourceDescriptorHeap[tex_slot(tab_b + 32u)];
    Texture2D<float4> tex_alt   = ResourceDescriptorHeap[tex_slot(tab_b + 64u)];

    ByteAddressBuffer raw_exp;
    uint base_exp;
    raw_open(tab_a + 128u, raw_exp, base_exp);
    float v599 = asfloat(WaveReadLaneFirst(raw_exp.Load(base_exp)));

    for (uint y_off = 0u; y_off < 64u; y_off += 8u)
    {
        uint py = base_y + y_off;
        if (py >= height)
        {
            continue;
        }
        float v339 = 0.5f + float(py);
        float v340 = v229 * v339;
        float v342 = saturate(mad(v229, v339, v231));
        float v343 = mad(v229, v339, v233);
        float v348 = saturate(lmul(v234, v340));
        float v353 = saturate(lmul(v236, v342));
        float v355 = saturate(v237 + v348);
        float v357 = saturate(v353 - v241);

        // Hoisted to outer Y loop (8x instead of 64x):
        float v467 = mad(v452, v355, v410);
        float v468 = mad(v458, v357, v443);
        float v469 = mad(v456, v355, v412);
        float v470 = mad(v457, v355, v414);
        float v471 = mad(v460, v357, v451);
        float v472 = mad(v459, v357, v444);

        float v487 = mad(v468 - v467, v340, v467);
        float v483 = mad(v472 - v469, v340, v469);
        float v485 = mad(v471 - v470, v340, v470);

        for (uint x_off = 0u; x_off < 64u; x_off += 8u)
        {
            uint px = base_x + x_off;
            if (px >= width)
            {
                continue;
            }
            float v374 = 0.5f + float(px);
            float v375 = v238 * v374;
            float v377 = saturate(mad(v238, v374, v240));

            float3 sc = tex_scene.SampleLevel(s0, float2(v375, v340), 0.0f).xyz;

            float v385 = saturate(lmul(v253, v377));
            float v390 = saturate(lmul(v254, v375));
            float v392 = saturate(v385 - v256);
            float v394 = saturate(v257 + v390);

            float v474 = mad(v466, v392, v455);
            float v475 = mad(v463, v394, v429);
            float v478 = mad(v461, v394, v425);
            float v479 = mad(v464, v392, v453);
            float v480 = mad(v462, v394, v427);
            float v481 = mad(v465, v392, v454);

            float v488 = mad(v474 - v475, v375, v475);
            float v489 = mad(v479 - v478, v375, v478);
            float v495 = mad(v481 - v480, v375, v480);

            float v510 = lmul(lmul(v485, sc.z), v488);
            float v515 = lmul(lmul(v487, sc.x), v489);
            float v520 = lmul(lmul(v483, sc.y), v495);

            float v594 = v510;
            float v595 = v515;
            float v596 = v520;

            if (v224)
            {
                float v578 = 0.0f;
                if (v225)
                {
                    float v523 = v375 - v285;
                    float v531 = mad(v290, v343, lmul(v286, v523));
                    float v532 = mad(v291, v343, lmul(v288, v523));
                    float v536 = lmul(v292, v531);
                    float v540 = lmul(v294, v532);
                    float v542 = mad(v540, v540, mad(v536, v536, v297));
                    float v572 = falloff_curve(lmul(v298, v542));
                    v578 = lmul(v300, v572);
                }
                float v580 = saturate(v578);
                float3 alt = tex_alt.SampleLevel(s0, float2(v375, v340), 0.0f).xyz;
                float v586 = saturate(mad(v580, v311, v312));
                v595 = mad(alt.x - v515, v586, v515);
                v596 = mad(alt.y - v520, v586, v520);
                v594 = mad(alt.z - v510, v586, v510);
            }

            float c_g = lmul(v599, v596);
            float c_r = lmul(v599, v595);
            float c_b = lmul(v599, v594);

            float lum = mad(
                asfloat(0x3d93a92au),
                c_b,
                mad(asfloat(0x3e59999au), c_r, asfloat(0x3f372474u) * c_g)
            );
            float clamped = min(max(v62, lum), v63);
            float v620 = log2(EPS + clamped) - v329;
            float v622 = v333 ? 0.0f : (v332 * v620);
            float v624 = saturate(v622);
            float v625 = 512.0f * v622;
            float v626 = 31.0f * v624;
            float v627 = frac(v626);
            uint v628 = uint(v626);
            float v629 = 1.0f - v627;

            uint bin0 = min(v628, 31u);
            uint bin1 = min(bin0 + 1u, 31u);

            uint w0_lo = uint(512.0f * v629) & 0xffffu;
            uint w0_hi = uint(lmul(v625, v629));
            uint w1_lo = uint(512.0f * v627) & 0xffffu;
            uint w1_hi = uint(lmul(v625, v627));

            uint pack0 = (w0_hi << 16u) | w0_lo;
            uint pack1 = (w1_hi << 16u) | w1_lo;

            uint unused_prev;
            InterlockedAdd(lds[lds_base + bin0], pack0, unused_prev);
            InterlockedAdd(lds[lds_base + bin1], pack1, unused_prev);
        }
    }

    GroupMemoryBarrierWithGroupSync();

    uint lane_id = (ty << 3u) + tx;
    if (lane_id < 32u)
    {
        float v674 = 1.0f / v332;
        float acc_w = 0.0f;
        float acc_v = 0.0f;

        for (uint step = 0u; step < 8u; step += 2u)
        {
            uint idx = lane_id + (step << 5u);
            uint w0  = lds[idx + 0u];
            uint w1  = lds[idx + 256u];
            uint w2  = lds[idx + 512u];
            uint w3  = lds[idx + 768u];
            uint w4  = lds[idx + 1024u];
            uint w5  = lds[idx + 1280u];
            uint w6  = lds[idx + 1536u];
            uint w7  = lds[idx + 1792u];
            uint w8  = lds[idx + 32u];
            uint w9  = lds[idx + 288u];
            uint w10 = lds[idx + 544u];
            uint w11 = lds[idx + 800u];
            uint w12 = lds[idx + 1056u];
            uint w13 = lds[idx + 1312u];
            uint w14 = lds[idx + 1568u];
            uint w15 = lds[idx + 1824u];

            accum_bin(w0,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w1,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w2,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w3,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w4,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w5,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w6,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w7,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w8,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w9,  v329, v332, v674, acc_w, acc_v);
            accum_bin(w10, v329, v332, v674, acc_w, acc_v);
            accum_bin(w11, v329, v332, v674, acc_w, acc_v);
            accum_bin(w12, v329, v332, v674, acc_w, acc_v);
            accum_bin(w13, v329, v332, v674, acc_w, acc_v);
            accum_bin(w14, v329, v332, v674, acc_w, acc_v);
            accum_bin(w15, v329, v332, v674, acc_w, acc_v);
        }

        RWTexture3D<float4> out_tex = ResourceDescriptorHeap[tex_slot(tab_b + 96u)];
        out_tex[uint3(group_id.x, group_id.y, lane_id)] = float4(acc_v, acc_w, acc_v, acc_v);
    }
}

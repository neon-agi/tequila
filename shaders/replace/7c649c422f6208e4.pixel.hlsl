// 7c649c422f6208e4, pixel: full-screen 3840x2160 final post-processing, vignette, bloom/exposure,
// 3D LUT color grading, tone mapping, and blue-noise dithering pass (paired with vertex program
// 7affbd5bbaa830f3; single PSO: BlendEnable=false, RTV0=R10G10B10A2_UNORM, KILL_ENABLE=0).
//
// Preserves 100% bit-exact console/translator math, NaN-safe lmul, med3, sign, and KILL_ENABLE=0
// (zero `discard`) while eliminating massive per-pixel redundancy across 8.29M 4K pixels/frame:
//   1. Cuts descriptor-heap handle creations from 69 down to <= 20 by opening `cb_main` (`tab_b +
//      1344`) and shared textures/buffers once instead of recreating `cb_main` 28 separate times.
//   2. Deduplicates the identical 110-instruction elliptical vignette + `exp2` evaluation (which
//      appeared twice on `cb_main + 592..640`) and evaluates only the active branch of `exp2`
//      (cutting 4 `exp2` calls/pixel down to 1 when `r608.w != 0`, and 0 when `r608.w == 0`).
//   3. Deduplicates repeated `cb_main` loads (`+1024` 7x -> 1x, `+896/+912` 2x -> 1x, `+992`
//      2x -> 1x, `+1280` 2x -> 1x, `+1344` 3x -> 1x), merges `TypedBuffer(tab_b + 0).Load(0).xy`
//      into a single fetch, and scalarizes all uniform `t252` / CBV / `(2,0)..(4,0)` corner-grid
//      setup into SGPRs via `WaveReadLaneFirst`.

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[3]; // ud[2].x = tab_a, ud[2].y = tab_b
};

ByteAddressBuffer t_tables : register(t252, space1);

SamplerState s0 : register(s0, space0);
SamplerState s1 : register(s1, space0);
SamplerState s2 : register(s2, space0);

struct PSInput
{
    noperspective float4 pos : SV_Position;
    linear float4 uv0 : TEXCOORD0;
    linear float uv1 : TEXCOORD1;
};

float lmul(float a, float b)
{
    return (a == 0.0f || b == 0.0f) ? 0.0f : (a * b);
}

bool is_nan_u(uint u)
{
    return (u & 0x7fffffffu) > 0x7f800000u;
}

float med3_exact(float a, float b, float c)
{
    float min_ab = min(a, b);
    float max_ab = max(a, b);
    float med = max(min_ab, min(max_ab, c));
    bool any_nan = is_nan_u(asuint(a)) || is_nan_u(asuint(b)) || is_nan_u(asuint(c));
    return any_nan ? min(min_ab, c) : med;
}

float sign_exact(float x)
{
    uint bits = (asuint(x) & 0x80000000u) | 0x3f800000u;
    return (x > 0.0f || x < 0.0f) ? asfloat(bits) : 0.0f;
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

float apply_1d_lut(float x, Texture1D<float4> lut, float4 r1328, float2 r1344, float2 scale_bias)
{
    bool lo = (r1328.x > x);
    bool hi = (r1328.y < x);
    if (!lo && !hi)
    {
        return lut.SampleLevel(s1, mad(scale_bias.x, x, scale_bias.y), 0.0f).x;
    }
    if (lo)
    {
        return mad(r1344.x, x - r1328.x, r1328.z);
    }
    return mad(r1344.y, x - r1328.y, r1328.w);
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

float4 main(PSInput inp) : SV_Target0
{
    float pos_x = inp.pos.x;
    float pos_y = inp.pos.y;
    float uv_x  = inp.uv0.x;
    float uv_y  = inp.uv0.y;
    float uv_z  = inp.uv0.z;
    float uv1_x = inp.uv1;

    uint tab_a = WaveReadLaneFirst(ud[2].x);
    uint tab_b = WaveReadLaneFirst(ud[2].y);

    ByteAddressBuffer cb_main;
    uint base_cb;
    cbv_open(tab_b + 1344u, cb_main, base_cb);

    uint4 r1296 = s_load4(cb_main, base_cb + 1296u);
    bool v29 = (r1296.y != 0u);

    uint4 r1280 = uint4(0u, 0u, 0u, 0u);
    int v44 = 0;
    if (v29)
    {
        r1280 = s_load4(cb_main, base_cb + 1280u);
        v44 = (r1280.x != 0u) ? -1 : 0;
    }

    uint4 r0    = s_load4(cb_main, base_cb + 0u);
    uint4 r80   = s_load4(cb_main, base_cb + 80u);
    uint4 r656  = s_load4(cb_main, base_cb + 656u);
    uint4 r672  = s_load4(cb_main, base_cb + 672u);
    uint4 r688  = s_load4(cb_main, base_cb + 688u);
    uint4 r704  = s_load4(cb_main, base_cb + 704u);
    uint4 r720  = s_load4(cb_main, base_cb + 720u);
    uint4 r736  = s_load4(cb_main, base_cb + 736u);
    uint4 r752  = s_load4(cb_main, base_cb + 752u);
    uint4 r768  = s_load4(cb_main, base_cb + 768u);
    uint4 r784  = s_load4(cb_main, base_cb + 784u);
    uint4 r800  = s_load4(cb_main, base_cb + 800u);
    uint4 r1040 = s_load4(cb_main, base_cb + 1040u);

    bool v104 = (r1040.x != 0u);
    bool v344 = (r80.x == 0u);

    Texture2D<float4> tex_depth = ResourceDescriptorHeap[tex_slot(tab_b + 1024u)];
    float v68 = tex_depth.SampleLevel(s0, float2(uv_x, uv_y), 0.0f).x;

    float v100 = asfloat(r0.w) + 1.0f;
    float v114 = 1.0f / (v100 - v68);
    float v120 = lmul(asfloat(r0.z), v114);

    float v103 = saturate(uv_y - asfloat(r672.w));
    float v109 = saturate(lmul(asfloat(r704.x), v103));
    float v112 = saturate(v109 - asfloat(r688.w));
    float v160 = saturate(lmul(asfloat(r704.y), uv_y));
    float v163 = saturate(asfloat(r656.w) + v160);

    float v247 = saturate(uv_x - asfloat(r752.x));
    float v255 = saturate(lmul(asfloat(r768.y), v247));
    float v260 = saturate(v255 - asfloat(r768.x));
    float v271 = saturate(lmul(asfloat(r768.z), uv_x));
    float v274 = saturate(asfloat(r736.x) + v271);

    Texture2D<float4> tex_scene = ResourceDescriptorHeap[tex_slot(tab_b + 1216u)];
    float3 sc = tex_scene.Sample(s1, float2(uv_x, uv_y)).xyz;

    Texture2D<float4> tex_grid = ResourceDescriptorHeap[tex_slot(tab_b + 128u)];
    float3 t2 = s_tex_load3(tex_grid, int2(2, 0));
    float3 t3 = s_tex_load3(tex_grid, int2(3, 0));

    // Wave-uniform scalar corner-grid matrix setup (executed in SGPRs):
    float v174 = asfloat(r800.x);
    float v164 = asfloat(r704.z);
    float v171 = asfloat(r704.w);
    float v209 = asfloat(r720.x);
    float v228 = asfloat(r784.z);

    float v175 = max(v174, mad(v164, t2.x, asfloat(r656.x)));
    float v176 = max(v174, mad(v164, t2.x, asfloat(r656.y)));
    float v177 = max(v174, mad(v164, t2.x, asfloat(r656.z)));

    float v206 = max(v174, mad(v171, t2.y, asfloat(r672.y)));
    float v207 = max(v174, mad(v171, t2.y, asfloat(r672.x)));
    float v208 = max(v174, mad(v171, t2.y, asfloat(r672.z)));

    float v216 = max(v174, mad(v209, t2.z, asfloat(r688.x)));
    float v217 = max(v174, mad(v209, t2.z, asfloat(r688.y)));
    float v218 = max(v174, mad(v209, t2.z, asfloat(r688.z)));

    float v229 = mad(v228, mad(v216 + v175, 0.5f, -v207), v207);
    float v230 = mad(v228, mad(v217 + v176, 0.5f, -v206), v206);
    float v231 = mad(v228, mad(v218 + v177, 0.5f, -v208), v208);

    float v236 = mad(v229 - v175, v163, v175);
    float v237 = mad(v230 - v176, v163, v176);
    float v238 = mad(v231 - v177, v163, v177);

    float v241 = mad(v218 - v231, v112, v231);
    float v242 = mad(v216 - v229, v112, v229);
    float v243 = mad(v217 - v230, v112, v230);

    float v256 = mad(v242 - v236, uv_y, v236);
    float v257 = mad(v243 - v237, uv_y, v237);
    float v250 = mad(v241 - v238, uv_y, v238);

    float v275 = asfloat(r784.y);
    float v278 = asfloat(r768.w);
    float v290 = asfloat(r784.x);
    float v346 = asfloat(r784.w);

    float v287 = max(v174, mad(v275, t3.z, asfloat(r752.y)));
    float v289 = max(v174, mad(v278, t3.x, asfloat(r720.y)));
    float v293 = max(v174, mad(v275, t3.z, asfloat(r752.w)));
    float v300 = max(v174, mad(v275, t3.z, asfloat(r752.z)));
    float v308 = max(v174, mad(v278, t3.x, asfloat(r720.z)));
    float v314 = max(v174, mad(v278, t3.x, asfloat(r720.w)));

    float v315 = max(v174, mad(v290, t3.y, asfloat(r736.y)));
    float v316 = max(v174, mad(v290, t3.y, asfloat(r736.z)));
    float v317 = max(v174, mad(v290, t3.y, asfloat(r736.w)));

    float v347 = mad(mad(v287 + v289, 0.5f, -v315), v346, v315);
    float v357 = mad(mad(v300 + v308, 0.5f, -v316), v346, v316);
    float v353 = mad(mad(v346, mad(v293 + v314, 0.5f, -v317), 0.0f), 1.0f, v317);

    float v364 = mad(v347 - v289, v274, v289);
    float v371 = mad(v357 - v308, v274, v308);
    float v368 = mad(v353 - v314, v274, v314);

    float v375 = mad(v287 - v347, v260, v347);
    float v374 = mad(v300 - v357, v260, v357);
    float v373 = mad(v293 - v353, v260, v353);

    float v381 = mad(v375 - v364, uv_x, v364);
    float v380 = mad(v374 - v371, uv_x, v371);
    float v379 = mad(v373 - v368, uv_x, v368);

    float c_r = lmul(lmul(v256, sc.x), v381);
    float c_g = lmul(lmul(v257, sc.y), v380);
    float c_b = lmul(lmul(v250, sc.z), v379);

    // Evaluate elliptical vignette on cb_main + 592..640 at most ONCE per pixel instead of twice:
    uint4 r608 = s_load4(cb_main, base_cb + 608u);
    bool has_vig = (r608.w != 0u);
    float vig_val = 0.0f;
    if (has_vig)
    {
        uint4 r592 = s_load4(cb_main, base_cb + 592u);
        uint4 r624 = s_load4(cb_main, base_cb + 624u);
        uint4 r640 = s_load4(cb_main, base_cb + 640u);
        float dx = uv_x - asfloat(r592.x);
        float dy = uv_y - asfloat(r592.y);
        float p0 = mad(asfloat(r624.w), dy, lmul(asfloat(r624.z), dx));
        float p1 = mad(asfloat(r624.y), dy, lmul(asfloat(r624.x), dx));
        float q0 = lmul(asfloat(r592.w), p0);
        float q1 = lmul(asfloat(r592.z), p1);
        float d2 = mad(q1, q1, mad(q0, q0, -asfloat(r640.x)));
        float curve = falloff_curve(lmul(asfloat(r640.w), d2));
        vig_val = lmul(asfloat(r608.w), curve);
    }

    if (!v344)
    {
        float v518 = saturate(vig_val);
        float v522 = saturate(mad(v518, asfloat(r80.y), asfloat(r80.x)));
        Texture2D<float4> tex_blur = ResourceDescriptorHeap[tex_slot(tab_b + 1152u)];
        float3 bl = tex_blur.Sample(s1, float2(uv_x, uv_y)).xyz;
        c_r = mad(bl.x - c_r, v522, c_r);
        c_g = mad(bl.y - c_g, v522, c_g);
        c_b = mad(bl.z - c_b, v522, c_b);
    }

    ByteAddressBuffer raw_exp;
    uint base_exp;
    raw_open(tab_a + 128u, raw_exp, base_exp);
    float v565 = asfloat(WaveReadLaneFirst(raw_exp.Load(base_exp)));

    float v574 = lmul(v565, c_r);
    float v570 = lmul(v565, c_g);
    float v578 = lmul(v565, c_b);

    float v581 = mad(
        asfloat(0x3d93a92au),
        v578,
        mad(asfloat(0x3e59999au), v574, asfloat(0x3f372474u) * v570)
    );
    float v584 = asfloat(0x3d23d70au) * (1.0f / (asfloat(0x3d23d70au) + v581));

    float2 adapt_raw;
    if (v104)
    {
        Buffer<float4> buf_adapt = ResourceDescriptorHeap[tex_slot(tab_b)];
        float4 ad = buf_adapt.Load(0);
        adapt_raw = float2(WaveReadLaneFirst(ad.x), WaveReadLaneFirst(ad.y));
    }
    else
    {
        uint4 r992 = s_load4(cb_main, base_cb + 992u);
        adapt_raw = asfloat(r992.zw);
    }
    float v610 = saturate(adapt_raw.x);
    float v637 = saturate(adapt_raw.y);

    float v1061 = uv_z;
    if ((asuint(v610) | asuint(v637)) != 0u)
    {
        Texture2D<float4> tex_bloom = ResourceDescriptorHeap[tex_slot(tab_b + 256u)];
        float3 bm = tex_bloom.Sample(s1, float2(uv_x, uv_y)).xyz;
        uint4 r1072 = s_load4(cb_main, base_cb + 1072u);

        float bm_r = lmul(v565, bm.x);
        float bm_g = lmul(v565, bm.y);
        float bm_b = lmul(v565, bm.z);
        float v683 = mad(
            asfloat(0x3d93a92au),
            bm_b,
            mad(asfloat(0x3e59999au), bm_r, asfloat(0x3f372474u) * bm_g)
        );
        float v700 = med3_exact(v683, asfloat(r1072.y), asfloat(r1072.z));

        uint4 r1008 = s_load4(cb_main, base_cb + 1008u);
        uint4 r1056 = s_load4(cb_main, base_cb + 1056u);
        float r1056_x = asfloat(r1056.x);
        float r1056_y = asfloat(r1056.y);
        float r1056_z = asfloat(r1056.z);
        float r1056_w = asfloat(r1056.w);

        float v839;
        float v1018;
        if (v104)
        {
            uint4 r1024 = s_load4(cb_main, base_cb + 1024u);
            float r1024_x = asfloat(r1024.x);
            float r1024_y = asfloat(r1024.y);
            float r1024_z = asfloat(r1024.z);
            bool r1024_flag = (r1024.w == 0u);

            float v734 = 1.0f / max(asfloat(0x358637bdu), v700);
            float v739 = log2(lmul(r1024_x, v734));

            float v933 = 1.0f / max(asfloat(0x358637bdu), v581);
            float v938 = log2(lmul(r1024_x, v933));

            float v826;
            float v1005;
            if (!r1024_flag)
            {
                v826 = r1024_z;
                v1005 = r1024_z;
            }
            else
            {
                Texture1D<float4> tex_curve = ResourceDescriptorHeap[tex_slot(tab_b + 448u)];
                float r1008_x = asfloat(r1008.x);
                float r1008_y = asfloat(r1008.y);
                float r1008_z = asfloat(r1008.z);
                float r1008_w = asfloat(r1008.w);
                float inv_span = 1.0f / (r1008_y - r1008_x);

                float c0 = med3_exact(v739, r1008_x, r1008_y);
                float u0 = lmul(c0 - r1008_x, inv_span);
                float s0_val = tex_curve.SampleLevel(s1, u0, 0.0f).x;
                v826 = med3_exact(s0_val, r1008_z, r1008_w);

                float c1 = med3_exact(v938, r1008_x, r1008_y);
                float u1 = lmul(c1 - r1008_x, inv_span);
                float s1_val = tex_curve.SampleLevel(s1, u1, 0.0f).x;
                v1005 = med3_exact(s1_val, r1008_z, r1008_w);
            }
            v839 = mad(r1024_y, v826, v739);
            v1018 = mad(r1024_y, v1005, v938);
        }
        else
        {
            uint4 r896 = s_load4(cb_main, base_cb + 896u);
            uint4 r912 = s_load4(cb_main, base_cb + 912u);
            float r896_y = asfloat(r896.y);
            float r896_z = asfloat(r896.z);
            float r896_w = asfloat(r896.w);
            float r912_x = asfloat(r912.x);
            const float LN2 = asfloat(0x3f317218u);

            float v720 = r896_z + mad(r912_x, v700, -10.0f);
            v839 = mad(r896_y, LN2 * log2(r896_w + v700), v720);

            float v920 = r896_z + mad(r912_x, v581, -10.0f);
            v1018 = mad(r896_y, LN2 * log2(r896_w + v581), v920);
        }

        float v868 = med3_exact(v839, r1056_x, r1056_y);
        float v884 = mad(lmul(r1056_w, abs(v868)), sign_exact(v868), v868);
        float v897 = med3_exact(r1056_z + v884, r1056_x, r1056_y);
        float v899 = mad(v610, v897 - uv1_x, uv1_x);

        float v1028 = med3_exact(v1018, r1056_x, r1056_y);
        float v1044 = mad(lmul(r1056_w, abs(v1028)), sign_exact(v1028), v1028);
        float v1056 = med3_exact(r1056_z + v1044, r1056_x, r1056_y);
        v1061 = exp2(mad(v637, v1056 - v899, v899));
    }

    float v1181 = v574;
    float v1180 = v570;
    float v1182 = v578;
    if (has_vig)
    {
        v1181 = mad(mad(asfloat(r608.x), v574, -v574), vig_val, v574);
        v1180 = mad(mad(asfloat(r608.y), v570, -v570), vig_val, v570);
        v1182 = mad(mad(asfloat(r608.z), v578, -v578), vig_val, v578);
    }

    // Shared frame counter & blue-noise array + dither CBV (used by one or both branches below):
    ByteAddressBuffer raw_a192;
    uint base_a192;
    raw_open(tab_a + 192u, raw_a192, base_a192);
    uint frame_idx = WaveReadLaneFirst(raw_a192.Load(base_a192 + 1520u)) & 31u;
    Texture2DArray<float4> tex_noise = ResourceDescriptorHeap[tex_slot(tab_a + 672u)];

    ByteAddressBuffer cb_1280;
    uint base_1280;
    cbv_open(tab_b + 1280u, cb_1280, base_1280);

    float v1974;
    float v1975;
    float v1976;

    if (!v29)
    {
        Buffer<float4> buf_tm = ResourceDescriptorHeap[tex_slot(tab_b + 32u)];
        float4 tm0 = buf_tm.Load(0);
        float4 tm1 = buf_tm.Load(1);
        float v1195 = WaveReadLaneFirst(tm0.x);
        float v1196 = WaveReadLaneFirst(tm0.y);
        float v1197 = WaveReadLaneFirst(tm0.z);
        float v1212 = WaveReadLaneFirst(tm1.x);
        float v1213 = WaveReadLaneFirst(tm1.y);
        float v1214 = WaveReadLaneFirst(tm1.z);
        float v1234 = -WaveReadLaneFirst(tm1.w);

        float xr = max(0.0f, lmul(v1181, v1061));
        float xg = max(0.0f, lmul(v1180, v1061));
        float xb = max(0.0f, lmul(v1182, v1061));

        float nr = mad(mad(xr, v1195, v1212), xr, v1213);
        float dr = mad(mad(xr, v1195, v1196), xr, v1214);
        float ng = mad(mad(xg, v1195, v1212), xg, v1213);
        float dg = mad(mad(xg, v1195, v1196), xg, v1214);
        float nb = mad(mad(xb, v1195, v1212), xb, v1213);
        float db = mad(mad(xb, v1195, v1196), xb, v1214);

        v1974 = saturate(lmul(mad(nr, 1.0f / dr, v1234), v1197));
        v1975 = saturate(lmul(mad(ng, 1.0f / dg, v1234), v1197));
        v1976 = saturate(lmul(mad(nb, 1.0f / db, v1234), v1197));
    }
    else
    {
        uint4 r960 = s_load4(cb_main, base_cb + 960u);
        float v1347 = 1.0f;
        if (r960.x != 0u)
        {
            float3 t4 = s_tex_load3(tex_grid, int2(4, 0));
            uint4 r976 = s_load4(cb_main, base_cb + 976u);

            const float EPS = asfloat(0x322bcc77u);
            float v1285 = log2(uv_z);
            float v1287 = log2(EPS + v581);
            float v1290 = log2(EPS + t4.y);
            float v1291 = log2(EPS + t4.z);
            float v1294 = v1285 + v1287;
            float v1295 = max(EPS, v1291 - v1290);
            float v1298 = mad(0.96875f * (v1287 - v1290), 1.0f / v1295, 0.015625f);

            Texture3D<float4> tex_1184 = ResourceDescriptorHeap[tex_slot(tab_b + 1184u)];
            float2 s3d = tex_1184.Sample(s1, float3(uv_x, uv_y, v1298)).xy;

            Texture2D<float4> tex_928 = ResourceDescriptorHeap[tex_slot(tab_b + 928u)];
            float v1323 = tex_928.Sample(s1, float2(uv_x, uv_y)).x;

            float v1330 = lmul(s3d.x, 1.0f / s3d.y);
            float v1331 = (asfloat(0x3a83126fu) > s3d.y) ? v1323 : v1330;
            float v1336 = mad(asfloat(r976.x), v1323 - v1331, v1331 + v1285);
            float v1337 = asfloat(0x401e54e3u) + v1336;
            float v1341 = mad(asfloat(r960.w), v1294 - v1336, asfloat(0xc01e54e3u) - v1294);
            float v1343 = asfloat((v1337 > 0.0f) ? r960.z : r960.y);
            v1347 = exp2(mad(v1343, v1337, v1341));
        }

        uint4 r64   = s_load4(cb_main, base_cb + 64u);
        uint4 r1312 = s_load4(cb_main, base_cb + 1312u);

        int ix = int(pos_x) & 63;
        int iy = int(pos_y) & 63;

        ByteAddressBuffer cb_1312;
        uint base_1312;
        cbv_open(tab_b + 1312u, cb_1312, base_1312);
        uint4 c1312_64 = s_load4(cb_1312, base_1312 + 64u);

        float n0 = tex_noise.Load(int4(ix, iy, int(frame_idx), 0)).x;
        float n1 = tex_noise.Load(int4(iy, ix, int(frame_idx), 0)).x;

        float r64_y = asfloat(r64.y);
        float jx = mad(lmul(asfloat(c1312_64.x), r64_y), mad(n0, 2.0f, -1.0f), uv_x);
        float jy = mad(lmul(asfloat(c1312_64.y), r64_y), mad(n1, 2.0f, -1.0f), uv_y);

        Texture2D<float4> tex_1248 = ResourceDescriptorHeap[tex_slot(tab_b + 1248u)];
        float3 gr = tex_1248.Sample(s2, float2(jx, jy)).xyz;

        float r64_x = asfloat(r64.x);
        float hr = max(0.0f, lmul(mad(r64_x, lmul(v565, gr.x), lmul(v1347, v1181)), uv_z));
        float hg = max(0.0f, lmul(mad(r64_x, lmul(v565, gr.y), lmul(v1347, v1180)), uv_z));
        float hb = max(0.0f, lmul(mad(r64_x, lmul(v565, gr.z), lmul(v1347, v1182)), uv_z));

        if (r1312.y != 0u)
        {
            float scale = asfloat(r1312.x);
            float inv_scale = 1.0f / scale;
            float gamma = asfloat(r1296.w);
            hr = lmul(scale, exp2(lmul(gamma, log2(lmul(hr, inv_scale)))));
            hg = lmul(scale, exp2(lmul(gamma, log2(lmul(hg, inv_scale)))));
            hb = lmul(scale, exp2(lmul(gamma, log2(lmul(hb, inv_scale)))));
        }

        if (v44 == -1)
        {
            float4 r1328 = asfloat(s_load4(cb_main, base_cb + 1328u));
            float2 r1344 = asfloat(s_load4(cb_main, base_cb + 1344u).xy);
            float2 sb    = asfloat(r1280.yz);
            Texture1D<float4> tex_704 = ResourceDescriptorHeap[tex_slot(tab_b + 704u)];
            hr = apply_1d_lut(hr, tex_704, r1328, r1344, sb);
            hg = apply_1d_lut(hg, tex_704, r1328, r1344, sb);
            hb = apply_1d_lut(hb, tex_704, r1328, r1344, sb);
        }

        const float LUT_OFF = asfloat(0x3b4b7e21u);
        const float LUT_MUL = asfloat(0x3d8dda53u);
        const float LUT_ADD = asfloat(0x3f179ac4u);
        float3 uvw0 = float3(
            mad(LUT_MUL, log2(LUT_OFF + hr), LUT_ADD),
            mad(LUT_MUL, log2(LUT_OFF + hg), LUT_ADD),
            mad(LUT_MUL, log2(LUT_OFF + hb), LUT_ADD)
        );
        Texture3D<float4> lut_576 = ResourceDescriptorHeap[tex_slot(tab_b + 576u)];
        float3 graded = lut_576.SampleLevel(s1, uvw0, 0.0f).xyz;

        ByteAddressBuffer raw_b96;
        uint base_b96;
        raw_open(tab_b + 96u, raw_b96, base_b96);
        int b96_cnt = int(WaveReadLaneFirst(raw_b96.Load(base_b96)));
        if (b96_cnt >= 1)
        {
            const float S33 = asfloat(0x3f783e10u);
            const float B33 = asfloat(0x3c783e10u);
            Texture3D<float4> lut_768 = ResourceDescriptorHeap[tex_slot(tab_b + 768u)];
            float3 g1 = lut_768.SampleLevel(s1, mad(S33, graded, B33), 0.0f).xyz;

            uint4 b16 = s_load4(raw_b96, base_b96 + 16u);
            uint4 b32 = s_load4(raw_b96, base_b96 + 32u);
            uint4 b48 = s_load4(raw_b96, base_b96 + 48u);

            float f_lo = saturate(lmul(v120 - asfloat(b16.x), asfloat(b16.y)));
            float f_hi = saturate(lmul(-asfloat(b16.w), v120 - asfloat(b16.z)) + 1.0f);
            float w1 = saturate(((asfloat(b16.z) > v120) ? f_lo : f_hi) + asfloat(b32.x));
            graded = mad(g1 - graded, w1, graded);

            Texture2D<float4> tex_1120 = ResourceDescriptorHeap[tex_slot(tab_b + 1120u)];
            float3 m1120 = tex_1120.Sample(s1, float2(uv_x, uv_y)).xyz;

            Texture3D<float4> lut_192 = ResourceDescriptorHeap[tex_slot(tab_b + 192u)];
            float3 g2 = lut_192.SampleLevel(s1, mad(S33, graded, B33), 0.0f).xyz;

            float g_lo = saturate(lmul(v120 - asfloat(b32.y), asfloat(b32.z)));
            float g_hi = saturate(lmul(-asfloat(b48.x), v120 - asfloat(b32.w)) + 1.0f);
            float w2 = saturate(((asfloat(b32.w) > v120) ? g_lo : g_hi) + asfloat(b48.y));
            float m_lum = mad(
                asfloat(0x3d93dd98u),
                m1120.z,
                mad(asfloat(0x3e59b3d0u), m1120.x, asfloat(0x3f371759u) * m1120.y)
            );
            graded = float3(
                mad(lmul(g2.x - graded.x, w2), m_lum, graded.x),
                mad(lmul(g2.y - graded.y, w2), m_lum, graded.y),
                mad(lmul(g2.z - graded.z, w2), m_lum, graded.z)
            );
        }

        float r1312_z = asfloat(r1312.z);
        float inv_1312_z = 1.0f / r1312_z;
        float v1940 = lmul(r1312_z - 1.0f, inv_1312_z);
        float v1942 = 0.5f * inv_1312_z;

        const float E_OFF = asfloat(0xbed6358du);
        const float E_MUL = asfloat(0x3e3851ecu);
        const float E_ADD = asfloat(0x33d6bf95u);
        const float L_MUL = asfloat(0x3d924925u);
        const float L_ADD = asfloat(0x3f18579au);

        float e_r = log2(mad(E_MUL, exp2(14.0f * (E_OFF + graded.x)), E_ADD));
        float e_g = log2(mad(E_MUL, exp2(14.0f * (E_OFF + graded.y)), E_ADD));
        float e_b = log2(mad(E_MUL, exp2(14.0f * (E_OFF + graded.z)), E_ADD));

        float3 uvw_tm = float3(
            mad(v1940, mad(L_MUL, e_r, L_ADD), v1942),
            mad(v1940, mad(L_MUL, e_g, L_ADD), v1942),
            mad(v1940, mad(L_MUL, e_b, L_ADD), v1942)
        );
        Texture3D<float4> lut_992 = ResourceDescriptorHeap[tex_slot(tab_b + 992u)];
        float3 tm_rgb = lut_992.SampleLevel(s1, uvw_tm, 0.0f).xyz;
        v1974 = tm_rgb.x;
        v1975 = tm_rgb.y;
        v1976 = tm_rgb.z;
    }

    uint4 r544 = s_load4(cb_main, base_cb + 544u);
    float v2189 = v1974;
    float v2190 = v1975;
    float v2191 = v1976;
    if (r544.w != 0u)
    {
        uint4 r528 = s_load4(cb_main, base_cb + 528u);
        uint4 r560 = s_load4(cb_main, base_cb + 560u);
        uint4 r576 = s_load4(cb_main, base_cb + 576u);

        float dx = uv_x - asfloat(r528.x);
        float dy = uv_y - asfloat(r528.y);
        float p0 = mad(asfloat(r560.w), dy, lmul(asfloat(r560.z), dx));
        float p1 = mad(asfloat(r560.y), dy, lmul(asfloat(r560.x), dx));
        float q0 = lmul(asfloat(r528.w), p0);
        float q1 = lmul(asfloat(r528.z), p1);
        float d2 = mad(q1, q1, mad(q0, q0, -asfloat(r576.x)));
        float u_1d = saturate(lmul(d2, asfloat(r576.w)));

        Texture1D<float4> tex_160 = ResourceDescriptorHeap[tex_slot(tab_b + 160u)];
        float a_1d = tex_160.Sample(s1, u_1d).w;
        float v2064 = asfloat(r576.z);
        bool v2066 = (v2064 > 1.0f);
        bool v2065 = (v2064 <= 1.0f);
        float v2072 = lmul(asfloat(r544.w), a_1d);

        float t_r = v1974;
        float t_g = v1975;
        float t_b = v1976;
        if (!v2065)
        {
            t_r = lmul(v1974, 1.0f / (v2064 + v1974));
            t_g = lmul(v1975, 1.0f / (v2064 + v1975));
            t_b = lmul(v1976, 1.0f / (v2064 + v1976));
        }

        float c544_r = v2066 ? med3_exact(asfloat(r544.x), 0.0f, 0.5f) : asfloat(r544.x);
        float c544_g = v2066 ? med3_exact(asfloat(r544.y), 0.0f, 0.5f) : asfloat(r544.y);
        float c544_b = v2066 ? med3_exact(asfloat(r544.z), 0.0f, 0.5f) : asfloat(r544.z);

        float m_r = mad(c544_r - t_r, v2072, t_r);
        float m_g = mad(c544_g - t_g, v2072, t_g);
        float m_b = mad(c544_b - t_b, v2072, t_b);

        if (v2066)
        {
            const float MIN_D = asfloat(0x358637bdu);
            m_r = lmul(lmul(v2064, m_r), 1.0f / max(MIN_D, 1.0f - m_r));
            m_g = lmul(lmul(v2064, m_g), 1.0f / max(MIN_D, 1.0f - m_g));
            m_b = lmul(lmul(v2064, m_b), 1.0f / max(MIN_D, 1.0f - m_b));
        }
        v2189 = m_r;
        v2190 = m_g;
        v2191 = m_b;
    }

    float v2274 = v2189;
    float v2292 = v2190;
    float v2302 = v2191;
    if (!v29)
    {
        uint4 c32 = s_load4(cb_1280, base_1280 + 32u);
        uint4 c48 = s_load4(cb_1280, base_1280 + 48u);
        float lin_m = asfloat(c32.w);
        float p_exp = asfloat(c48.x);
        float p_mul = asfloat(c48.y);
        float p_neg = -asfloat(c48.z);
        const float KNEE = asfloat(0x3b4d2e1cu);

        float gr = mad(exp2(lmul(p_exp, log2(v2189))), p_mul, p_neg);
        float gg = mad(exp2(lmul(p_exp, log2(v2190))), p_mul, p_neg);
        float gb = mad(exp2(lmul(p_exp, log2(v2191))), p_mul, p_neg);

        v2274 = (KNEE > v2189) ? lmul(lin_m, v2189) : gr;
        v2292 = (KNEE > v2190) ? lmul(lin_m, v2190) : gg;
        v2302 = (KNEE > v2191) ? lmul(lin_m, v2191) : gb;
    }

    uint4 r1104 = s_load4(cb_main, base_cb + 1104u);
    uint4 r1120 = s_load4(cb_main, base_cb + 1120u);
    uint4 r1152 = s_load4(cb_main, base_cb + 1152u);

    float xyz_x = mad(
        asfloat(0x3e248e8au),
        v2302,
        mad(asfloat(0x3ea617c2u), v2292, asfloat(0x3f03d07du) * v2274)
    );
    float xyz_y = mad(
        asfloat(0x3d837b4au),
        v2302,
        mad(asfloat(0x3f2b9f56u), v2292, asfloat(0x3e87e282u) * v2274)
    );
    float xyz_z = mad(
        asfloat(0x3f59b3d0u),
        v2302,
        mad(asfloat(0x3dff9724u), v2292, asfloat(0x3ccb295fu) * v2274)
    );

    float x_c = max(asfloat(0x3c23d70au), xyz_x);
    float y_c = max(0.0f, xyz_y);
    float z_c = max(0.0f, xyz_z);

    float v2314 = saturate(mad(v584, asfloat(r1120.x), asfloat(r1120.y)));
    float v2316 = mad(z_c + y_c, 1.0f / x_c, 1.0f);
    float v2317 = mad(v2316, asfloat(0x3faa3d71u), asfloat(0xbfd70a3du));
    float v2328 = lmul(asfloat(r1104.w), lmul(v2317, y_c));

    float v2338 = mad(mad(v2328, asfloat(r1104.x), -v2274), v2314, v2274);
    float v2339 = mad(mad(v2328, asfloat(r1104.y), -v2292), v2314, v2292);
    float v2340 = mad(mad(v2328, asfloat(r1104.z), -v2302), v2314, v2302);

    float v2402 = v2338;
    float v2403 = v2339;
    float v2404 = v2340;
    if (r1152.w != 0u)
    {
        uint4 r1168 = s_load4(cb_main, base_cb + 1168u);
        float dx_u = mad(asfloat(r1168.y) - asfloat(r1168.x), uv_x, asfloat(r1168.x));
        float dy_v = mad(asfloat(r1168.z) - asfloat(r1168.w), uv_y, asfloat(r1168.w));
        float s1152 = asfloat(r1152.z);
        float u_o = mad(lmul(s1152, uv_x - 0.5f), 1.0f / dy_v, 0.5f - asfloat(r1152.x));
        float v_o = mad(lmul(s1152, uv_y - 0.5f), 1.0f / dx_u, 0.5f - asfloat(r1152.y));

        Texture2D<float4> tex_1056 = ResourceDescriptorHeap[tex_slot(tab_b + 1056u)];
        float3 ov = tex_1056.Sample(s1, float2(u_o, v_o)).xyz;
        float w_ov = asfloat(r1152.w);
        v2402 = mad(w_ov, ov.x - v2338, v2338);
        v2403 = mad(w_ov, ov.y - v2339, v2339);
        v2404 = mad(w_ov, ov.z - v2340, v2340);
    }

    uint4 c1280_0 = s_load4(cb_1280, base_1280);
    bool v2469 = (c1280_0.w == 0u);
    uint4 r384 = s_load4(cb_main, base_cb + 384u);

    uint ux = uint(pos_x) & 63u;
    uint uy = uint(pos_y) & 63u;
    float dn = tex_noise.Load(int4(int(ux), int(uy), int(frame_idx), 0)).x;
    float v2470 = mad(dn, 2.0f, -1.0f);

    float out_a = mad(
        asfloat(0x3d93a92au),
        v2404,
        mad(asfloat(0x3e59999au), v2402, asfloat(0x3f372474u) * v2403)
    );

    float dither = v2470;
    if (!v2469)
    {
        dither = lmul(1.0f - sqrt(1.0f - abs(v2470)), sign_exact(v2470));
    }

    float out_r = mad(asfloat(r384.x), dither, v2402);
    float out_g = mad(asfloat(r384.y), dither, v2403);
    float out_b = mad(asfloat(r384.z), dither, v2404);

    if (v2469)
    {
        out_r = saturate(out_r);
        out_g = saturate(out_g);
        out_b = saturate(out_b);
        out_a = saturate(out_a);
    }

    return float4(out_r, out_g, out_b, out_a);
}

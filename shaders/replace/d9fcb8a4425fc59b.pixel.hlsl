// d9fcb8a4425fc59b, pixel: G-buffer alpha-tested foliage / vegetation material shader
// (paired with mesh program df4b2c7798c14c90, ~20 draws/frame; 0.38 ms avg / 0.76 ms max at 4K).
//
// Preserves 100% exact console/translator math, NaN-safe lmul, IGN dither, distance fade,
// octahedral normal encode/decode, Fresnel roughness, and Toksvig quad normal variance while
// eliminating heavy per-pixel redundancy:
//   1. Cuts descriptor-heap handle creations from 21 down to 10 (opens cb_frame 1x instead of 4x,
//      cb_obj 1x instead of 3x, cb_alpha 1x instead of 2x, tex_albedo 1x instead of 2x,
//      samp82 1x instead of 2x; direct constant SamplerDescriptorHeap[82] / [67]).
//   2. Eliminates the redundant second IGN dither + cb_frame reload on the lod <= 0 branch
//      (reuses the identical dither value already computed at entry).
//   3. Merges 3 separate material texture-index rawBufferLoads (+ 6 overflow guards) into a single
//      scalarized Load3, and merges duplicate cb_obj +176 loads into one Load4.
//   4. Evaluates the early fade dither discard BEFORE interpolating TEXCOORD1..7, and defers
//      camera Fresnel, albedo tint, and motion-vector CBV/math until AFTER all alpha discards.
//   5. Eliminates redundant double f32->f16->f32 unpacks and helper-lane wave broadcasts on
//      already-uniform CBV jitter values.

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[4]; // ud[2].x = tab_a, ud[2].y = tab_b, ud[2].z = tab_c, ud[3].z = mat_off
};

ByteAddressBuffer t_tables : register(t252, space1);

struct PSInput
{
    linear float clip0               : SV_ClipDistance0;
    noperspective float4 pos         : SV_Position;
    nointerpolation uint4 tc0        : TEXCOORD0;
    linear float4 tc1                : TEXCOORD1;
    linear float4 tc2                : TEXCOORD2;
    linear float2 tc4                : TEXCOORD4;
    linear float2 tc5                : TEXCOORD5;
    linear float3 tc6                : TEXCOORD6;
    linear float tc7                 : TEXCOORD7;
    nointerpolation bool is_front    : SV_IsFrontFace;
};

struct PSOutput
{
    float4 rt0 : SV_Target0;
    float4 rt1 : SV_Target1;
    float2 rt2 : SV_Target2;
};

float lmul(float a, float b)
{
    return (a == 0.0f || b == 0.0f) ? 0.0f : (a * b);
}

ByteAddressBuffer open_cbv_off(uint table_byte, out uint base)
{
    uint w = WaveReadLaneFirst(t_tables.Load((table_byte >> 5u) << 2u));
    bool is_heap = ((int)w < 0);
    uint slot = is_heap ? HEAP_VIEW_SLOT : (w & 0x0fffffffu);
    base = is_heap ? (w << 4u) : ((w >> 26u) & 12u);
    return ResourceDescriptorHeap[slot];
}

ByteAddressBuffer open_cbv_zero(uint table_byte, out uint base)
{
    uint w = WaveReadLaneFirst(t_tables.Load((table_byte >> 5u) << 2u));
    bool is_heap = ((int)w < 0);
    uint slot = is_heap ? HEAP_VIEW_SLOT : (w & 0x0fffffffu);
    base = is_heap ? (w << 4u) : 0u;
    return ResourceDescriptorHeap[slot];
}

PSOutput main(PSInput inp)
{
    uint tab_a = ud[2].x;
    uint tab_b = ud[2].y;
    uint tab_c = ud[2].z;
    uint mat_off = ud[3].z;

    // 1. Early IGN fade dither discard (before interpolating tc1..tc7).
    uint cb_frame_base;
    ByteAddressBuffer cb_frame = open_cbv_off(tab_a + 1760u, cb_frame_base);
    uint frame_idx = WaveReadLaneFirst(cb_frame.Load(cb_frame_base + 1520u));
    float f_idx = (float)((frame_idx + 9u) & 63u);

    float ign_y = mad(asfloat(0x40b2d2d8u), f_idx, inp.pos.y);
    float ign_x = mad(asfloat(0x40b2d2d8u), f_idx, inp.pos.x);
    float dither = frac(asfloat(0x4253ee82u) * frac(mad(asfloat(0x3d897143u), ign_x, asfloat(0x3bbf4590u) * ign_y)));

    float fade = f16tof32(inp.tc0.y >> 16u);
    if (dither > fade * fade)
    {
        discard;
    }

    // 2. Material bindless texture indices (albedo, spec/rough, normal) & object CBV.
    uint cb_mat_base;
    ByteAddressBuffer cb_mat = open_cbv_off(tab_a + 2752u, cb_mat_base);
    uint mat_addr = mat_off + cb_mat_base;
    uint a0 = min((mat_addr < cb_mat_base) ? mat_off : mat_addr, 0x7fffffc0u);
    uint3 tex_raw = WaveReadLaneFirst(cb_mat.Load3(a0));
    uint tex_albedo_slot = tex_raw.x & 0x07ffffffu;
    uint tex_spec_slot   = tex_raw.y & 0x07ffffffu;
    uint tex_norm_slot   = tex_raw.z & 0x07ffffffu;

    Texture2D<float4> tex_albedo = ResourceDescriptorHeap[tex_albedo_slot];
    SamplerState samp82 = SamplerDescriptorHeap[82u];

    // CalculateLOD must execute before the distance-fade discard to match quad derivatives.
    float lod = tex_albedo.CalculateLevelOfDetail(samp82, inp.tc5);
    bool lod_le_zero = (0.0f >= lod);

    uint cb_obj_base;
    ByteAddressBuffer cb_obj = open_cbv_zero(tab_c, cb_obj_base);
    float normal_scale = asfloat(WaveReadLaneFirst(cb_obj.Load(cb_obj_base + 44u))); // +32 + 12 (.w)
    uint dist_fade_flag = WaveReadLaneFirst(cb_obj.Load(cb_obj_base + 200u));        // +192 + 8 (.z)

    // 3. Distance-fade dither discard (reuses cb_frame and dither).
    if (dist_fade_flag != 0u)
    {
        uint2 df = WaveReadLaneFirst(cb_frame.Load2(cb_frame_base + 1512u));
        float dist_fade = saturate(lmul(asfloat(df.y), inp.pos.w - asfloat(df.x)));
        if (dither > min(1.0f, dist_fade))
        {
            discard;
        }
    }

    // 4. Sample foliage textures (reuses tex_albedo and samp82).
    SamplerState samp67 = SamplerDescriptorHeap[67u];
    Texture2D<float4> tex_norm = ResourceDescriptorHeap[tex_norm_slot];
    Texture2D<float4> tex_spec = ResourceDescriptorHeap[tex_spec_slot];

    float2 nm_raw  = tex_norm.Sample(samp67, inp.tc5).xy;
    float3 sp_raw  = tex_spec.Sample(samp67, inp.tc5).xyz;
    float4 alb_raw = tex_albedo.Sample(samp82, inp.tc5);

    // 5. Decode octahedral vertex normal (tc0.z) & build tangent basis (f16-quantized as console).
    float ox = mad(f16tof32(inp.tc0.z), 2.0f, -1.0f);
    float oy = mad(f16tof32(inp.tc0.z >> 16u), 2.0f, -1.0f);
    float oz = (1.0f - abs(ox)) - abs(oy);
    float ot = saturate(max(-oz, -oz));
    float ox2 = ox + ((0.0f <= ox) ? -ot : ot);
    float oy2 = oy + ((0.0f <= oy) ? -ot : ot);
    float inv_olen = rsqrt(mad(oz, oz, mad(ox2, ox2, oy2 * oy2)));
    float3 oct_n = float3(lmul(ox2, inv_olen), lmul(oy2, inv_olen), lmul(inv_olen, oz));

    float3 Nv = float3(f16tof32(f32tof16(inp.tc1.x)), f16tof32(f32tof16(inp.tc1.y)), f16tof32(f32tof16(inp.tc1.z)));
    float3 Tv = float3(f16tof32(f32tof16(inp.tc2.x)), f16tof32(f32tof16(inp.tc2.y)), f16tof32(f32tof16(inp.tc2.z)));
    float b_sign = f16tof32(inp.tc0.w >> 16u);

    float3 Bv = float3(
        b_sign * mad(Nv.z, Tv.y, -(Nv.y * Tv.z)),
        b_sign * mad(Nv.x, Tv.z, -(Nv.z * Tv.x)),
        b_sign * mad(Nv.y, Tv.x, -(Nv.x * Tv.y))
    );

    float3 Ts = normal_scale * Tv;
    float3 Bs = float3(lmul(normal_scale, Bv.x), lmul(normal_scale, Bv.y), lmul(normal_scale, Bv.z));

    float nx = mad(nm_raw.x, 2.0f, -1.0f);
    float ny = mad(nm_raw.y, 2.0f, -1.0f);
    float nz_sq = max(asfloat(0x38d1b717u), mad(-nx, nx, mad(-ny, ny, 1.0f)));
    float nz = asfloat(532487669 + (asint(nz_sq) >> 1));

    float3 N_flip = inp.is_front ? Nv : -Nv;
    float3 wn_ts = float3(
        mad(nz, N_flip.x, mad(Ts.x, nx, lmul(Bs.x, ny))),
        mad(nz, N_flip.y, mad(Ts.y, nx, lmul(Bs.y, ny))),
        mad(nz, N_flip.z, mad(Ts.z, nx, lmul(Bs.z, ny)))
    );

    // 6. Foliage normal blend (must complete before alpha discard for Toksvig quad ops).
    uint cb_fol_base;
    ByteAddressBuffer cb_fol = open_cbv_off(tab_a + 2528u, cb_fol_base);
    uint fol_flags   = WaveReadLaneFirst(cb_fol.Load(cb_fol_base + 0u));
    uint fol_blend_u = WaveReadLaneFirst(cb_fol.Load(cb_fol_base + 24u));

    uint4 obj176 = WaveReadLaneFirst(cb_obj.Load4(cb_obj_base + 176u));
    float blend_base  = (asfloat(fol_blend_u) >= 0.0f) ? asfloat(fol_blend_u) : asfloat(obj176.x);
    float alpha_scale = asfloat(obj176.z);
    uint tint_param_u = obj176.w;

    float tc1_w = f16tof32(f32tof16(inp.tc1.w));
    float n_blend = saturate(mad(tc1_w, 1.0f, blend_base));
    float3 N_mix = float3(
        mad(n_blend, oct_n.x - wn_ts.x, wn_ts.x),
        mad(n_blend, oct_n.y - wn_ts.y, wn_ts.y),
        mad(n_blend, oct_n.z - wn_ts.z, wn_ts.z)
    );
    float inv_nlen = rsqrt(mad(N_mix.z, N_mix.z, mad(N_mix.x, N_mix.x, N_mix.y * N_mix.y)));
    float3 N = float3(lmul(N_mix.x, inv_nlen), lmul(N_mix.y, inv_nlen), lmul(N_mix.z, inv_nlen));

    // 7. Alpha test / LOD-0 dither discard (reuses dither and cb_alpha).
    uint cb_alpha_base;
    ByteAddressBuffer cb_alpha = open_cbv_off(tab_a + 1600u, cb_alpha_base);
    float alpha_mul = asfloat(WaveReadLaneFirst(cb_alpha.Load(cb_alpha_base + 628u)));
    float alpha = saturate(lmul(lmul(alpha_scale, alb_raw.a), alpha_mul));

    if (lod_le_zero)
    {
        if (dither > lmul(alpha, 2.0f))
        {
            discard;
        }
    }
    else
    {
        float alpha_ref = asfloat(WaveReadLaneFirst(cb_alpha.Load(cb_alpha_base + 12u)));
        if (alpha_ref > alpha)
        {
            discard;
        }
    }

    // 8. Toksvig normal-variance roughness & octahedral normal encode.
    float3 N_q0 = float3(QuadReadLaneAt(N.x, 0), QuadReadLaneAt(N.y, 0), QuadReadLaneAt(N.z, 0));
    float3 dNdx = float3(QuadReadLaneAt(N.x, 1), QuadReadLaneAt(N.y, 1), QuadReadLaneAt(N.z, 1)) - N_q0;
    float3 dNdy = float3(QuadReadLaneAt(N.x, 2), QuadReadLaneAt(N.y, 2), QuadReadLaneAt(N.z, 2)) - N_q0;
    float var_sum = mad(dNdx.z, dNdx.z, mad(dNdx.x, dNdx.x, dNdx.y * dNdx.y))
                  + mad(dNdy.z, dNdy.z, mad(dNdy.x, dNdy.x, dNdy.y * dNdy.y));
    float var_scale = asfloat(WaveReadLaneFirst(cb_frame.Load(cb_frame_base + 1568u))) + 1.0f;
    float toksvig = sqrt(min(asfloat(0x3e3851ecu), lmul(asfloat(0x3e22f983u) * var_sum, var_scale)));

    // 9. Camera Fresnel roughness (deferred past all discards).
    float tc2_w = f16tof32(f32tof16(inp.tc2.w));
    float rough0 = saturate(mad(tc2_w, 1.0f, sp_raw.y));
    uint cb_cam_base;
    ByteAddressBuffer cb_cam = open_cbv_zero(tab_b + 320u, cb_cam_base);
    float3 cam_off = asfloat(WaveReadLaneFirst(cb_cam.Load3(cb_cam_base + 192u)));
    float3 V_raw = cam_off + inp.tc6;
    float inv_vlen = rsqrt(mad(V_raw.z, V_raw.z, mad(V_raw.x, V_raw.x, V_raw.y * V_raw.y)));
    float3 V = float3(lmul(V_raw.x, inv_vlen), lmul(V_raw.y, inv_vlen), lmul(V_raw.z, inv_vlen));
    float ndotv = mad(-N.z, V.z, mad(N.x, -V.x, -lmul(N.y, V.y)));
    float om = saturate(1.0f - ndotv);
    float om2 = om * om;
    float om4 = om2 * om2;
    float om8 = om4 * om4;
    float om10 = om8 * om2;
    float fresnel_boost = asfloat(WaveReadLaneFirst(cb_obj.Load(cb_obj_base + 256u))) + 1.0f;
    float rough_fresnel = mad(om10, mad(fresnel_boost, rough0, -rough0), rough0);
    float smoothness = saturate(1.0f - (rough_fresnel + toksvig));

    // 10. Albedo vertex-color tint (deferred past all discards).
    float3 vcol = float3(
        f16tof32(inp.tc0.x & 0xffffu),
        f16tof32(inp.tc0.x >> 16u),
        f16tof32(inp.tc0.y & 0xffffu)
    );
    bool use_spec_tint = ((fol_flags & 1u) != 0u);
    float3 albedo;
    if (use_spec_tint && tint_param_u != 0u)
    {
        float luma = mad(asfloat(0x3d93a92au), alb_raw.b, mad(asfloat(0x3e59999au), alb_raw.r, asfloat(0x3f372474u) * alb_raw.g));
        float sat_w = saturate(lmul(16.0f * asfloat(tint_param_u), luma));
        float tint_f = sp_raw.z;
        albedo = mad(mad(sat_w, vcol, -alb_raw.rgb), tint_f, alb_raw.rgb);
    }
    else
    {
        float tint_f = use_spec_tint ? 0.0f : asfloat(tint_param_u);
        float3 factor = mad(tint_f, vcol - 1.0f, 1.0f);
        albedo = float3(lmul(factor.x, alb_raw.r), lmul(factor.y, alb_raw.g), lmul(factor.z, alb_raw.b));
    }

    // 11. Octahedral normal encode & motion vectors (deferred past all discards).
    float inv_l1 = 1.0f / (abs(N.y) + abs(N.x) + abs(N.z));
    float fold = saturate(lmul(N.z, -inv_l1));
    float nx_l1 = lmul(N.x, inv_l1);
    float ny_l1 = lmul(N.y, inv_l1);
    float oct_out_x = mad(mad(N.x, inv_l1, (0.0f <= nx_l1) ? fold : -fold), 0.5f, 0.5f);
    float oct_out_y = mad(mad(N.y, inv_l1, (0.0f <= ny_l1) ? fold : -fold), 0.5f, 0.5f);

    uint cb_mv_base;
    ByteAddressBuffer cb_mv = open_cbv_off(tab_b + 128u, cb_mv_base);
    uint2 mv_jitter = WaveReadLaneFirst(cb_mv.Load2(cb_mv_base + 68u));
    float inv_tc7 = 1.0f / inp.tc7;
    float mv_x = (lmul(inp.tc4.x, inv_tc7) - inp.pos.x) + asfloat(mv_jitter.x) * 0.5f;
    float mv_y = (lmul(inp.tc4.y, inv_tc7) - inp.pos.y) + asfloat(mv_jitter.y) * 0.5f;

    PSOutput o;
    o.rt0 = float4(albedo, smoothness);
    o.rt1 = float4(oct_out_x, oct_out_y, 1.0f - sp_raw.x, 0.0f);
    o.rt2 = float2(mv_x, mv_y);
    return o;
}

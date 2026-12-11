// 34fb51b8a0312e82: structured SM 6.6 HLSL override with keep-translation-views, dominator descriptor/CBV CSE, and WaveReadLaneFirst SGPR scalarization.
#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0) { uint4 _ud[2]; };
ByteAddressBuffer _t252 : register(t252, space1);
SamplerState _s0 : register(s0, space0);
SamplerState _s1 : register(s1, space0);

int4 _sload4(int4 v) { return int4(WaveReadLaneFirst(v.x), WaveReadLaneFirst(v.y), WaveReadLaneFirst(v.z), WaveReadLaneFirst(v.w)); }

[numthreads(32, 1, 1)]
void main(uint3 _gid : SV_GroupID, uint3 _gtid : SV_GroupThreadID, uint _gidx : SV_GroupIndex)
{
    int v14 = 0;
    int v16 = 0;
    int v18 = 0;
    float v19 = 0.0f;
    float v20 = 0.0f;
    int v32 = 0;
    int v40 = 0;
    int v41 = 0;
    float v42 = 0.0f;
    float v43 = 0.0f;
    float v44 = 0.0f;
    float v45 = 0.0f;
    bool v46 = false;
    bool v47 = false;
    bool v48 = false;
    int v50 = 0;
    bool v54 = false;
    bool v69 = false;
    bool v70 = false;
    int v153 = 0;
    float v154 = 0.0f;
    bool v155 = false;
    bool v158 = false;
    int v165 = 0;
    int v168 = 0;
    int v170 = 0;
    int v172 = 0;
    float v173 = 0.0f;
    bool v175 = false;
    float v180 = 0.0f;
    float v181 = 0.0f;
    float v186 = 0.0f;
    int v231 = 0;
    int v232 = 0;
    bool v233 = false;
    bool v235 = false;
    bool v238 = false;
    int v287 = 0;
    int v299 = 0;
    float v396 = 0.0f;
    bool v399 = false;
    float v403 = 0.0f;
    int v404 = 0;
    float v410 = 0.0f;
    int v411 = 0;
    float v414 = 0.0f;
    float v415 = 0.0f;
    int v422 = 0;
    float v424 = 0.0f;
    int v457 = 0;
    float v472 = 0.0f;
    bool v495 = false;
    float v498 = 0.0f;
    float v506 = 0.0f;
    float v507 = 0.0f;
    float v513 = 0.0f;
    int v514 = 0;
    float v519 = 0.0f;
    bool v520 = false;
    int v523 = 0;
    float v525 = 0.0f;
    int v526 = 0;
    float v532 = 0.0f;
    float v537 = 0.0f;
    float v542 = 0.0f;
    int v543 = 0;
    int v558 = 0;
    int v566 = 0;
    int v567 = 0;
    int v569 = 0;
    int v570 = 0;
    float v589 = 0.0f;
    float v593 = 0.0f;
    float v596 = 0.0f;
    float v598 = 0.0f;
    int v607 = 0;
    float v612 = 0.0f;
    int v613 = 0;
    float v619 = 0.0f;
    int v620 = 0;
    float v668 = 0.0f;
    float v669 = 0.0f;
    float v670 = 0.0f;
    float v671 = 0.0f;
    float v673 = 0.0f;
    float v674 = 0.0f;
    float v675 = 0.0f;
    float v676 = 0.0f;
    int v688 = 0;
    int v690 = 0;
    int v692 = 0;
    int v694 = 0;
    float v776 = 0.0f;
    float v778 = 0.0f;
    float v782 = 0.0f;
    int v783 = 0;
    float v785 = 0.0f;
    float v786 = 0.0f;
    float v787 = 0.0f;
    float v788 = 0.0f;
    float v792 = 0.0f;
    bool v793 = false;
    int v799 = 0;
    int v805 = 0;
    int v808 = 0;
    int v809 = 0;
    int v811 = 0;
    int v812 = 0;
    int v813 = 0;
    int v816 = 0;
    bool v818 = false;
    bool v819 = false;
    float v820 = 0.0f;
    float v822 = 0.0f;
    bool v825 = false;
    float v828 = 0.0f;
    bool v830 = false;
    float v833 = 0.0f;
    float v834 = 0.0f;
    float v837 = 0.0f;
    float v840 = 0.0f;
    bool v864 = false;
    int v865 = 0;
    float v866 = 0.0f;
    float v871 = 0.0f;
    float v878 = 0.0f;
    float v880 = 0.0f;
    float v940 = 0.0f;
    int v941 = 0;
    int v963 = 0;
    float v964 = 0.0f;
    float v965 = 0.0f;
    float v966 = 0.0f;
    float v967 = 0.0f;
    int v968 = 0;
    bool v971 = false;
    bool v984 = false;
    float v997 = 0.0f;
    int v1000 = 0;
    float v1007 = 0.0f;
    float v1009 = 0.0f;
    int v1069 = 0;
    float v1070 = 0.0f;
    float v1090 = 0.0f;
    float v1091 = 0.0f;
    int v1092 = 0;
    float v1093 = 0.0f;
    float v1094 = 0.0f;
    float v1095 = 0.0f;
    int v1096 = 0;
    bool v1099 = false;
    float v1123 = 0.0f;
    int v1127 = 0;
    float v1134 = 0.0f;
    int v1137 = 0;
    bool v1138 = false;
    int v1198 = 0;
    float v1199 = 0.0f;
    float v1220 = 0.0f;
    int v1221 = 0;
    int v1222 = 0;
    int v1223 = 0;
    float v1224 = 0.0f;
    float v1225 = 0.0f;
    float v1226 = 0.0f;
    float v1228 = 0.0f;
    bool v1242 = false;
    float v1255 = 0.0f;
    int v1258 = 0;
    float v1265 = 0.0f;
    float v1267 = 0.0f;
    int v1327 = 0;
    int v1328 = 0;
    float v1329 = 0.0f;
    float v1349 = 0.0f;
    float v1350 = 0.0f;
    int v1351 = 0;
    int v1352 = 0;
    float v1353 = 0.0f;
    float v1354 = 0.0f;
    float v1355 = 0.0f;
    bool v1357 = false;
    float v1409 = 0.0f;
    int v1410 = 0;
    float v1415 = 0.0f;
    int v1416 = 0;
    float v1421 = 0.0f;
    float v1428 = 0.0f;
    float v1434 = 0.0f;
    int v1436 = 0;
    int v1504 = 0;
    bool v1518 = false;
    float v1580 = 0.0f;
    float v1587 = 0.0f;
    float v1599 = 0.0f;
    float v1604 = 0.0f;
    float v1617 = 0.0f;
    float v1621 = 0.0f;
    float v1625 = 0.0f;
    float v1657 = 0.0f;
    bool v1671 = false;
    bool v1732 = false;
    float v1740 = 0.0f;
    bool v1744 = false;
    int v1763 = 0;
    int v1848 = 0;
    int v1849 = 0;
    int v1850 = 0;
    int v1851 = 0;
    int v1852 = 0;
    float v1853 = 0.0f;
    float v1854 = 0.0f;
    int v1855 = 0;
    int v1856 = 0;
    int v1857 = 0;
    float v1858 = 0.0f;
    int v1859 = 0;
    float v1860 = 0.0f;
    float v1861 = 0.0f;
    float v1862 = 0.0f;
    int v1863 = 0;
    int v1864 = 0;
    int v1865 = 0;
    int v1866 = 0;
    int v1867 = 0;
    float v1868 = 0.0f;
    int v1873 = 0;
    int v1874 = 0;
    int v1875 = 0;
    int v1876 = 0;
    int v1877 = 0;
    float v1878 = 0.0f;
    float v1879 = 0.0f;
    int v1880 = 0;
    int v1881 = 0;
    int v1882 = 0;
    float v1883 = 0.0f;
    int v1884 = 0;
    float v1885 = 0.0f;
    float v1886 = 0.0f;
    float v1887 = 0.0f;
    int v1888 = 0;
    int v1889 = 0;
    int v1890 = 0;
    int v1891 = 0;
    int v1892 = 0;
    float v1893 = 0.0f;
    float v1894 = 0.0f;
    bool v1897 = false;
    float v1902 = 0.0f;
    int v1903 = 0;
    float v1909 = 0.0f;
    int v1910 = 0;
    float v1911 = 0.0f;
    float v1916 = 0.0f;
    int v1917 = 0;
    int v1930 = 0;
    int v1934 = 0;
    bool v1935 = false;
    int v2014 = 0;
    int v2015 = 0;
    int v2016 = 0;
    int v2017 = 0;
    int v2018 = 0;
    int v2019 = 0;
    int v2020 = 0;
    int v2023 = 0;
    int v2024 = 0;
    int v2025 = 0;
    int v2028 = 0;
    int v2029 = 0;
    int v2030 = 0;
    int v2033 = 0;
    int v2034 = 0;
    int v2035 = 0;
    float v2037 = 0.0f;
    float v2038 = 0.0f;
    float v2039 = 0.0f;
    float v2040 = 0.0f;
    float v2041 = 0.0f;
    float v2042 = 0.0f;
    int v2069 = 0;
    float v2105 = 0.0f;
    float v2205 = 0.0f;
    int v2225 = 0;
    int v2230 = 0;
    int v2231 = 0;
    float v2234 = 0.0f;
    int v2235 = 0;
    int v2236 = 0;
    float v2239 = 0.0f;
    float v2241 = 0.0f;
    float v2242 = 0.0f;
    float v2243 = 0.0f;
    float v2244 = 0.0f;
    float v2256 = 0.0f;
    float v2257 = 0.0f;
    float v2269 = 0.0f;
    float v2270 = 0.0f;
    float v2271 = 0.0f;
    float v2272 = 0.0f;
    int v2320 = 0;
    float v2344 = 0.0f;
    float v2354 = 0.0f;
    float v2358 = 0.0f;
    float v2362 = 0.0f;
    float v2488 = 0.0f;
    float v2489 = 0.0f;
    float v2490 = 0.0f;
    float v2517 = 0.0f;
    int v2518 = 0;
    float v2522 = 0.0f;
    int v2523 = 0;
    float v2527 = 0.0f;
    int v2528 = 0;
    int v2606 = 0;
    bool v2609 = false;
    int v2675 = 0;
    int v2676 = 0;
    int v2677 = 0;
    int v2678 = 0;
    float v2697 = 0.0f;
    float v2701 = 0.0f;
    float v2705 = 0.0f;
    float v2842 = 0.0f;
    float v2858 = 0.0f;
    float v2862 = 0.0f;
    float v2866 = 0.0f;
    float v2874 = 0.0f;
    float v2878 = 0.0f;
    float v2882 = 0.0f;
    float v2947 = 0.0f;
    float v2948 = 0.0f;
    float v2949 = 0.0f;
    float v2970 = 0.0f;
    float v2971 = 0.0f;
    float v2972 = 0.0f;
    float v2992 = 0.0f;
    int v2993 = 0;
    float v2997 = 0.0f;
    int v2998 = 0;
    float v3002 = 0.0f;
    int v3003 = 0;
    int v3072 = 0;
    float v3112 = 0.0f;
    float v3114 = 0.0f;
    float v3116 = 0.0f;
    float v3162 = 0.0f;
    float v3163 = 0.0f;
    float v3164 = 0.0f;
    int v3192 = 0;
    int v3193 = 0;
    int v3195 = 0;
    int v3196 = 0;
    int v2279 = 0;
    int v2321 = 0;
    int v33 = 0;
    int v2251 = 0;
    int v1492 = 0;
    int v2044 = 0;
    int v2264 = 0;
    bool _act_0 = true;
    bool _act_51 = false;
    bool _act_72 = false;
    bool _act_77 = false;
    bool _act_96 = false;
    bool _act_115 = false;
    bool _act_152 = false;
    bool _act_157 = false;
    bool _act_209 = false;
    bool _act_230 = false;
    bool _act_237 = false;
    bool _act_621 = false;
    bool _act_638 = false;
    bool _act_794 = false;
    bool _act_798 = false;
    bool _act_800 = false;
    bool _act_804 = false;
    bool _act_844 = false;
    bool _act_882 = false;
    bool _act_939 = false;
    bool _act_962 = false;
    bool _act_976 = false;
    bool _act_1011 = false;
    bool _act_1068 = false;
    bool _act_1089 = false;
    bool _act_1104 = false;
    bool _act_1140 = false;
    bool _act_1197 = false;
    bool _act_1219 = false;
    bool _act_1234 = false;
    bool _act_1269 = false;
    bool _act_1326 = false;
    bool _act_1348 = false;
    bool _act_1633 = false;
    bool _act_1656 = false;
    bool _act_1748 = false;
    bool _act_1762 = false;
    bool _act_1847 = false;
    bool _act_1869 = false;
    bool _act_1872 = false;
    bool _act_1936 = false;
    bool _act_2006 = false;
    bool _act_2013 = false;
    bool _act_2047 = false;
    bool _act_2048 = false;
    bool _act_2254 = false;
    bool _act_2255 = false;
    bool _act_2267 = false;
    bool _act_2268 = false;
    bool _act_2282 = false;
    bool _act_2283 = false;
    bool _act_2286 = false;
    bool _act_2364 = false;
    bool _act_2487 = false;
    bool _act_2529 = false;
    bool _act_2585 = false;
    bool _act_2595 = false;
    bool _act_2605 = false;
    bool _act_2612 = false;
    bool _act_2630 = false;
    bool _act_2664 = false;
    bool _act_2674 = false;
    bool _act_2680 = false;
    bool _act_2707 = false;
    bool _act_2888 = false;
    bool _act_2946 = false;
    bool _act_2969 = false;
    bool _act_3005 = false;
    bool _act_3061 = false;
    bool _act_3071 = false;
    bool _act_3080 = false;
    bool _act_3120 = false;
    bool _act_3161 = false;
    bool _act_3191 = false;
    bool _act_3194 = false;
    bool _act_3198 = false;
    bool _act_3203 = false;
    bool _act_3222 = false;
    bool _act_3241 = false;
    bool _act_3278 = false;
    int v1 = int(_gid.x);
    int v2 = int(_gid.y);
    int v3 = int(_gidx);
    int v7 = int(uint(v3) + uint(0));
    int v8 = int(uint(v7) & uint(7));
    int v9 = int(uint(v7) >> (uint(3) & 31u));
    int v10 = int(uint(v9) & uint(3));
    int4 v13 = asint(_ud[1]);
    v14 = v13.y;
    int v15 = int(uint(v1) << (uint(3) & 31u));
    v16 = int(uint(v15) + uint(v8));
    int v17 = int(uint(v2) << (uint(2) & 31u));
    v18 = int(uint(v17) + uint(v10));
    v19 = float(uint(v16));
    v20 = float(uint(v18));
    int v21 = int(uint(v14) + uint(896));
    int v22 = int(uint(v21) >> (uint(5) & 31u));
    int v23 = int(uint(v22) << (uint(2) & 31u));
    int4 v26 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v23)))), 0, 0, 0);
    int v27 = v26.x;
    bool v28 = (v27 < 0);
    int v29 = int(uint(v27) & uint(268435455));
    int v30 = (v28 ? int(HEAP_VIEW_SLOT) : v29);
    int v31 = int(uint(v27) << (uint(4) & 31u));
    v32 = (v28 ? v31 : 0);
    v33 = int(min(uint(v30), NULL_SLOT));
    int v36 = int(uint(v32) + uint(16));
    ByteAddressBuffer _h_0_35 = ResourceDescriptorHeap[uint(v33)];
    int4 v37 = _sload4(asint(_h_0_35.Load4(uint(v36))));
    int v38 = v37.x;
    int v39 = v37.y;
    v40 = v37.z;
    v41 = v37.w;
    v42 = asfloat(v38);
    v43 = (v42 + -1.0f);
    v44 = asfloat(v39);
    v45 = (v44 + -1.0f);
    v46 = (v43 < v19);
    v47 = (v45 < v20);
    v48 = (v47 || v46);
    v50 = v13.x;
    if (v48)
    {
        _act_3278 = true;
    }
    else
    {
        _act_51 = true;
    }
    if (_act_51)
    {
        bool v52 = (!v46);
        bool v53 = (!v47);
        v54 = (v53 && v52);
        int v55 = int(uint(v50) + uint(2752));
        int v56 = int(uint(v55) >> (uint(5) & 31u));
        int v57 = int(uint(v56) << (uint(2) & 31u));
        int4 v58 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v57)))), 0, 0, 0);
        int v59 = v58.x;
        int v60 = int(uint(v59) & uint(-805306369));
        int v61 = int(min(uint(v60), NULL_SLOT));
        Texture2D<float4> _h_1_63 = ResourceDescriptorHeap[uint(v61)];
        float4 v64 = _h_1_63.Load(int3(v16, v18, 0));
        float v65 = v64.x;
        int v66 = asint(v65);
        int v67 = (v54 ? v66 : 0);
        float v68 = (v54 ? v65 : 0.0f);
        v69 = (0.0f == v68);
        v70 = (!v69);
        bool v71 = (v70 || v48);
        if (v71)
        {
            int _phi_152_153 = v67;
            float _phi_152_154 = v19;
            v153 = _phi_152_153;
            v154 = _phi_152_154;
            _act_152 = true;
        }
        else
        {
            _act_72 = true;
        }
    }
    if (_act_72)
    {
        int v73 = int(uint(v32) + uint(32));
        int4 v74 = _sload4(asint(_h_0_35.Load4(uint(v73))));
        int v75 = v74.w;
        bool v76 = (v75 == 0);
        if (v76)
        {
            _act_96 = true;
        }
        else
        {
            _act_77 = true;
        }
    }
    if (_act_77)
    {
        int v78 = int(uint(v14) + uint(736));
        int v79 = int(uint(v78) >> (uint(5) & 31u));
        int v80 = int(uint(v79) << (uint(2) & 31u));
        int4 v81 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v80)))), 0, 0, 0);
        int v82 = v81.x;
        int v83 = int(uint(v82) & uint(-805306369));
        int v84 = int(min(uint(v83), NULL_SLOT));
        RWTexture2D<float4> _h_3_86 = ResourceDescriptorHeap[uint(v84)];
        _h_3_86[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        int v87 = int(uint(v14) + uint(640));
        int v88 = int(uint(v87) >> (uint(5) & 31u));
        int v89 = int(uint(v88) << (uint(2) & 31u));
        int4 v90 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v89)))), 0, 0, 0);
        int v91 = v90.x;
        int v92 = int(uint(v91) & uint(-805306369));
        int v93 = int(min(uint(v92), NULL_SLOT));
        RWTexture2D<float4> _h_3_95 = ResourceDescriptorHeap[uint(v93)];
        _h_3_95[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        _act_115 = true;
    }
    if (_act_96)
    {
        int v97 = int(uint(v14) + uint(704));
        int v98 = int(uint(v97) >> (uint(5) & 31u));
        int v99 = int(uint(v98) << (uint(2) & 31u));
        int4 v100 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v99)))), 0, 0, 0);
        int v101 = v100.x;
        int v102 = int(uint(v101) & uint(-805306369));
        int v103 = int(min(uint(v102), NULL_SLOT));
        RWTexture2D<float4> _h_4_105 = ResourceDescriptorHeap[uint(v103)];
        _h_4_105[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        int v106 = int(uint(v14) + uint(672));
        int v107 = int(uint(v106) >> (uint(5) & 31u));
        int v108 = int(uint(v107) << (uint(2) & 31u));
        int4 v109 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v108)))), 0, 0, 0);
        int v110 = v109.x;
        int v111 = int(uint(v110) & uint(-805306369));
        int v112 = int(min(uint(v111), NULL_SLOT));
        RWTexture2D<float4> _h_4_114 = ResourceDescriptorHeap[uint(v112)];
        _h_4_114[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        _act_115 = true;
    }
    if (_act_115)
    {
        int v116 = int(uint(v14) >> (uint(5) & 31u));
        int v117 = int(uint(v116) << (uint(2) & 31u));
        int4 v118 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v117)))), 0, 0, 0);
        int v119 = v118.x;
        bool v120 = (v119 < 0);
        int v121 = int(uint(v119) & uint(268435455));
        int v122 = (v120 ? int(HEAP_VIEW_SLOT) : v121);
        int v123 = int(uint(v119) << (uint(4) & 31u));
        int v124 = int(min(uint(v122), NULL_SLOT));
        int v127 = int(uint(v119) >> (uint(26) & 31u));
        int v128 = int(uint(v127) & uint(12));
        int v129 = (v120 ? v123 : v128);
        int v130 = int(uint(56) + uint(v129));
        ByteAddressBuffer _h_5_126 = ResourceDescriptorHeap[uint(v124)];
        int4 v131 = int4(WaveReadLaneFirst(asint(_h_5_126.Load(uint(v130)))), 0, 0, 0);
        int v132 = v131.x;
        float v133 = asfloat(v132);
        int v134 = int(uint(v14) + uint(512));
        int v135 = int(uint(v134) >> (uint(5) & 31u));
        int v136 = int(uint(v135) << (uint(2) & 31u));
        int4 v137 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v136)))), 0, 0, 0);
        int v138 = v137.x;
        int v139 = int(uint(v138) & uint(-805306369));
        int v140 = int(min(uint(v139), NULL_SLOT));
        RWTexture2D<float4> _h_5_142 = ResourceDescriptorHeap[uint(v140)];
        _h_5_142[uint2(uint(v16), uint(v18))] = float4(v133, v133, v133, v133);
        int v143 = int(uint(v14) + uint(576));
        int v144 = int(uint(v143) >> (uint(5) & 31u));
        int v145 = int(uint(v144) << (uint(2) & 31u));
        int4 v146 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v145)))), 0, 0, 0);
        int v147 = v146.x;
        int v148 = int(uint(v147) & uint(-805306369));
        int v149 = int(min(uint(v148), NULL_SLOT));
        RWTexture2D<float4> _h_5_151 = ResourceDescriptorHeap[uint(v149)];
        _h_5_151[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        return;
    }
    if (_act_152)
    {
        v155 = (v69 || v48);
        _act_157 = true;
    }
    if (_act_157)
    {
        v158 = (v70 && v54);
        int v159 = int(uint(1) + uint(v16));
        int v160 = (v158 ? v159 : 0);
        int v161 = int(uint(1) + uint(v18));
        int v162 = (v158 ? v161 : 0);
        float v163 = (0.5f + v154);
        float v164 = (v158 ? v163 : v154);
        v165 = asint(v164);
        float v166 = (0.5f + v20);
        float v167 = (v158 ? v166 : v20);
        v168 = asint(v167);
        int v169 = int(uint(v160) >> (uint(1) & 31u));
        v170 = (v158 ? v169 : 0);
        int v171 = int(uint(v162) >> (uint(1) & 31u));
        v172 = (v158 ? v171 : 0);
        v173 = asfloat(v40);
        float v174 = (v173 * v164);
        v175 = (v173 == 0.0f);
        bool v176 = (v164 == 0.0f);
        bool v177 = (v175 || v176);
        float v178 = (v177 ? 0.0f : v174);
        float v179 = saturate(v178);
        v180 = (v158 ? v179 : 0.0f);
        v181 = asfloat(v41);
        float v182 = (v181 * v167);
        bool v183 = (v167 == 0.0f);
        float v184 = (v183 ? 0.0f : v182);
        float v185 = saturate(v184);
        v186 = (v158 ? v185 : 0.0f);
        int v187 = (v158 ? 0 : v165);
        int v188 = int(uint(v50) + uint(3936));
        int v189 = int(uint(v188) >> (uint(5) & 31u));
        int v190 = int(uint(v189) << (uint(2) & 31u));
        int4 v191 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v190)))), 0, 0, 0);
        int v192 = v191.x;
        bool v193 = (v192 < 0);
        int v194 = int(uint(v192) & uint(268435455));
        int v195 = (v193 ? int(HEAP_VIEW_SLOT) : v194);
        int v196 = int(uint(v192) << (uint(4) & 31u));
        int v197 = (v193 ? v196 : 0);
        int v198 = int(min(uint(v195), NULL_SLOT));
        int v201 = int(uint(v197) + uint(2512));
        ByteAddressBuffer _h_7_200 = ResourceDescriptorHeap[uint(v198)];
        int4 v202 = _sload4(asint(_h_7_200.Load4(uint(v201))));
        int v203 = v202.z;
        int v204 = v202.w;
        bool v205 = (v203 == 0);
        bool v206 = (v204 == 0);
        bool v207 = (v206 || v205);
        bool v208 = (v158 && v207);
        if (v208)
        {
            int _phi_230_231 = v187;
            int _phi_230_232 = v168;
            v231 = _phi_230_231;
            v232 = _phi_230_232;
            _act_230 = true;
        }
        else
        {
            _act_209 = true;
        }
    }
    if (_act_209)
    {
        int v210 = int(uint(v16) >> (uint(4) & 31u));
        int v211 = (v158 ? v210 : v165);
        int v212 = int(uint(v18) >> (uint(4) & 31u));
        int v213 = (v158 ? v212 : v168);
        int v214 = int(uint(v50) + uint(1792));
        int v215 = int(uint(v214) >> (uint(5) & 31u));
        int v216 = int(uint(v215) << (uint(2) & 31u));
        int4 v217 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v216)))), 0, 0, 0);
        int v218 = v217.x;
        int v219 = int(uint(v218) & uint(-805306369));
        int v220 = int(min(uint(v219), NULL_SLOT));
        Texture2D<uint4> _h_8_222 = ResourceDescriptorHeap[uint(v220)];
        int4 v223 = int4(_h_8_222.Load(int3(v211, v213, 0)));
        int v224 = v223.x;
        int v225 = (v158 ? v224 : v165);
        bool v226 = (0 != v225);
        bool v227 = (v226 && v158);
        int v228 = (v227 ? 1 : 0);
        int v229 = (v158 ? v228 : v165);
        int _phi_230_231 = v229;
        int _phi_230_232 = v213;
        v231 = _phi_230_231;
        v232 = _phi_230_232;
        _act_230 = true;
    }
    if (_act_230)
    {
        v233 = (0 == v231);
        bool v234 = (!v233);
        v235 = (v234 || v155);
        if (v233)
        {
            _act_237 = true;
        }
        else
        {
            _act_3198 = true;
        }
    }
    if (_act_237)
    {
        v48 = false;
        v54 = true;
        v69 = false;
        v70 = true;
        v155 = false;
        v158 = true;
        v233 = true;
        v235 = false;
        v238 = true;
        float v239 = mad(v186, -2.0f, 1.0f);
        float v240 = (v238 ? v239 : 0.0f);
        int v241 = int(uint(v14) + uint(64));
        int v242 = int(uint(v241) >> (uint(5) & 31u));
        int v243 = int(uint(v242) << (uint(2) & 31u));
        int4 v244 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v243)))), 0, 0, 0);
        int v245 = v244.x;
        int v246 = int(uint(v245) & uint(-805306369));
        int v247 = int(min(uint(v246), NULL_SLOT));
        Texture2D<float4> _h_10_249 = ResourceDescriptorHeap[uint(v247)];
        float4 v250 = _h_10_249.Load(int3(v16, v18, 0));
        float v251 = v250.x;
        int v252 = asint(v251);
        float v253 = v250.y;
        int v254 = asint(v253);
        float v255 = v250.z;
        int v256 = (v238 ? v252 : v231);
        int v257 = (v238 ? v254 : v232);
        int v258 = int(uint(v14) + uint(192));
        int v259 = int(uint(v258) >> (uint(5) & 31u));
        int v260 = int(uint(v259) << (uint(2) & 31u));
        int4 v261 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v260)))), 0, 0, 0);
        int v262 = v261.x;
        int v263 = int(uint(v262) & uint(-805306369));
        int v264 = int(min(uint(v263), NULL_SLOT));
        Texture2D<uint4> _h_10_266 = ResourceDescriptorHeap[uint(v264)];
        int4 v267 = int4(_h_10_266.Load(int3(v16, v18, 0)));
        int v268 = v267.x;
        int v269 = (v238 ? v268 : 0);
        int v270 = int(uint(v50) + uint(736));
        int v271 = int(uint(v270) >> (uint(5) & 31u));
        int v272 = int(uint(v271) << (uint(2) & 31u));
        int4 v273 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v272)))), 0, 0, 0);
        int v274 = v273.x;
        bool v275 = (v274 < 0);
        int v276 = int(uint(v274) & uint(268435455));
        int v277 = (v275 ? int(HEAP_VIEW_SLOT) : v276);
        int v278 = int(uint(v274) << (uint(4) & 31u));
        int v279 = int(min(uint(v277), NULL_SLOT));
        int v282 = int(uint(v274) >> (uint(26) & 31u));
        int v283 = int(uint(v282) & uint(12));
        int v284 = (v275 ? v278 : v283);
        ByteAddressBuffer _h_10_281 = ResourceDescriptorHeap[uint(v279)];
        int4 v285 = _sload4(int4(asint(_h_10_281.Load2(uint(v284))), 0, 0));
        int v286 = v285.x;
        v287 = v285.y;
        int v288 = int(uint(v50) + uint(1856));
        int v289 = int(uint(v288) >> (uint(5) & 31u));
        int v290 = int(uint(v289) << (uint(2) & 31u));
        int4 v291 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v290)))), 0, 0, 0);
        int v292 = v291.x;
        int v293 = int(uint(v292) & uint(-805306369));
        int v294 = int(min(uint(v293), NULL_SLOT));
        Texture2D<uint4> _h_10_296 = ResourceDescriptorHeap[uint(v294)];
        int4 v297 = int4(_h_10_296.Load(int3(v16, v18, 0)));
        int v298 = v297.y;
        v299 = (v238 ? v298 : 0);
        int v300 = int(uint(v14) + uint(480));
        int v301 = int(uint(v300) >> (uint(5) & 31u));
        int v302 = int(uint(v301) << (uint(2) & 31u));
        int4 v303 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v302)))), 0, 0, 0);
        int v304 = v303.x;
        int v305 = int(uint(v304) & uint(-805306369));
        int v306 = int(min(uint(v305), NULL_SLOT));
        Texture2D<float4> _h_10_308 = ResourceDescriptorHeap[uint(v306)];
        float4 v309 = _h_10_308.Load(int3(v16, v18, 0));
        float v310 = v309.x;
        float v311 = v309.y;
        float v312 = v309.z;
        int v313 = int(uint(v14) >> (uint(5) & 31u));
        int v314 = int(uint(v313) << (uint(2) & 31u));
        int4 v315 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v314)))), 0, 0, 0);
        int v316 = v315.x;
        bool v317 = (v316 < 0);
        int v318 = int(uint(v316) & uint(268435455));
        int v319 = (v317 ? int(HEAP_VIEW_SLOT) : v318);
        int v320 = int(uint(v316) << (uint(4) & 31u));
        int v321 = int(min(uint(v319), NULL_SLOT));
        int v324 = int(uint(v316) >> (uint(26) & 31u));
        int v325 = int(uint(v324) & uint(12));
        int v326 = (v317 ? v320 : v325);
        int v327 = int(uint(8) + uint(v326));
        ByteAddressBuffer _h_10_323 = ResourceDescriptorHeap[uint(v321)];
        int4 v328 = _sload4(asint(_h_10_323.Load4(uint(v327))));
        int v329 = v328.x;
        int v330 = v328.y;
        int v331 = v328.z;
        int v332 = v328.w;
        int v333 = int(uint(24) + uint(v326));
        int4 v334 = _sload4(asint(_h_10_323.Load4(uint(v333))));
        int v335 = v334.x;
        int v336 = v334.y;
        int v337 = v334.z;
        int v338 = v334.w;
        int v339 = int(uint(40) + uint(v326));
        int4 v340 = _sload4(asint(_h_10_323.Load4(uint(v339))));
        int v341 = v340.x;
        int v342 = v340.y;
        int v343 = v340.z;
        float v344 = asfloat(v330);
        float v345 = (v344 + 1.0f);
        float v346 = (v238 ? v345 : 0.0f);
        int v347 = asint(v346);
        float v348 = asfloat(v342);
        float v349 = asfloat(v343);
        float v350 = mad(v240, v348, v349);
        float v351 = (v238 ? v350 : 0.0f);
        float v352 = asfloat(v332);
        float v353 = asfloat(v335);
        float v354 = mad(v352, v240, v353);
        float v355 = (v238 ? v354 : 0.0f);
        float v356 = asfloat(v153);
        float v357 = (v346 - v356);
        float v358 = (v238 ? v357 : v356);
        float v359 = (1.0f / v358);
        float v360 = (v238 ? v359 : v356);
        int v361 = asint(v360);
        float v362 = asfloat(v256);
        float v363 = (asfloat(0x437f0000u) * v362);
        float v364 = (v238 ? v363 : v362);
        int v365 = asint(v364);
        float v366 = asfloat(v257);
        float v367 = (asfloat(0x437f0000u) * v366);
        float v368 = (v238 ? v367 : v366);
        int v369 = asint(v368);
        float v370 = (v238 ? v255 : 0.0f);
        float v371 = (asfloat(0x437f0000u) * v370);
        float v372 = (v238 ? v371 : 0.0f);
        int v373 = int(uint(v364));
        int v374 = (v238 ? v373 : v365);
        int v375 = int(uint(v368));
        int v376 = (v238 ? v375 : v369);
        int v377 = int(uint(v376) << (uint(8) & 31u));
        int v378 = int(uint(v377) | uint(v374));
        int v379 = (v238 ? v378 : v365);
        int v380 = int(uint(v372));
        int v381 = (v238 ? v380 : v369);
        int v382 = int(uint(v381) << (uint(16) & 31u));
        int v383 = int(uint(v382) | uint(v379));
        int v384 = (v238 ? v383 : v369);
        int v385 = int(uint(4095) & uint(v379));
        int v386 = (v238 ? v385 : v365);
        int v387 = int(uint(v269) >> (uint(4) & 31u));
        int v388 = int(uint(v387) & uint(7));
        int v389 = (v238 ? v388 : 0);
        int v390 = int(uint(v384) >> (uint(12) & 31u));
        int v391 = int(uint(v390) & uint(4095));
        int v392 = (v238 ? v391 : v369);
        float v393 = float(uint(v386));
        float v394 = asfloat(v386);
        float v395 = (v238 ? v393 : v394);
        v396 = asfloat(v286);
        float v397 = (v238 ? v311 : 0.0f);
        float v398 = (v396 * v397);
        v399 = (v396 == 0.0f);
        bool v400 = (v397 == 0.0f);
        bool v401 = (v399 || v400);
        float v402 = (v401 ? 0.0f : v398);
        v403 = (v238 ? v402 : 0.0f);
        v404 = asint(v403);
        float v405 = (v238 ? v310 : 0.0f);
        float v406 = (v396 * v405);
        bool v407 = (v405 == 0.0f);
        bool v408 = (v399 || v407);
        float v409 = (v408 ? 0.0f : v406);
        v410 = (v238 ? v409 : 0.0f);
        v411 = asint(v410);
        int v412 = int(uint(v389) & uint(255));
        float v413 = float(uint(v412));
        v414 = asfloat(v389);
        v415 = (v238 ? v413 : v414);
        float v416 = float(uint(v392));
        float v417 = asfloat(v392);
        float v418 = (v238 ? v416 : v417);
        float v419 = mad(asfloat(0x3a000801u), v395, -1.0f);
        float v420 = (v238 ? v419 : v394);
        int v421 = int(uint(7) & uint(v299));
        v422 = (v238 ? v421 : 0);
        float v423 = (asfloat(0x3e124925u) * v415);
        v424 = (v238 ? v423 : 0.0f);
        float v425 = mad(asfloat(0x3a000801u), v418, -1.0f);
        float v426 = (v238 ? v425 : v417);
        float v427 = abs(v420);
        float v428 = (1.0f - v427);
        float v429 = (v238 ? v428 : 0.0f);
        bool v430 = (0.0f <= v426);
        float v431 = abs(v426);
        float v432 = (v429 - v431);
        float v433 = (v238 ? v432 : 0.0f);
        float v434 = (asfloat(0x80000000u) - v433);
        float v435 = max(v434, v434);
        float v436 = saturate(v435);
        float v437 = (v238 ? v436 : 0.0f);
        bool v438 = (v430 && v238);
        float v439 = (asfloat(0x80000000u) - v437);
        float v440 = (v438 ? v439 : v437);
        float v441 = (v238 ? v440 : 0.0f);
        int v442 = asint(v441);
        bool v443 = (0.0f <= v420);
        float v444 = (v441 + v426);
        float v445 = (v238 ? v444 : v417);
        bool v446 = (v443 && v238);
        float v447 = (v446 ? v439 : v437);
        float v448 = (v238 ? v447 : 0.0f);
        int v449 = int(uint(v269) >> (uint(7) & 31u));
        int v450 = (v238 ? v449 : v442);
        int v451 = int(uint(15) & uint(v269));
        int v452 = (v238 ? v451 : 0);
        float v453 = (v445 * v445);
        float v454 = (v238 ? v453 : 0.0f);
        float v455 = (v448 + v420);
        float v456 = (v238 ? v455 : 0.0f);
        v457 = asint(v456);
        float v458 = mad(v180, 2.0f, -1.0f);
        float v459 = (v238 ? v458 : 0.0f);
        float v460 = asfloat(v337);
        float v461 = asfloat(v338);
        float v462 = mad(v460, v240, v461);
        float v463 = (v238 ? v462 : v394);
        int v464 = int(uint(1) & uint(v450));
        int v465 = (v238 ? v464 : v347);
        float v466 = asfloat(v329);
        float v467 = (v466 * v360);
        bool v468 = (v466 == 0.0f);
        bool v469 = (v360 == 0.0f);
        bool v470 = (v468 || v469);
        float v471 = (v470 ? 0.0f : v467);
        v472 = (v238 ? v471 : 0.0f);
        float v473 = mad(v456, v456, v454);
        float v474 = (v238 ? v473 : 0.0f);
        float v475 = asfloat(v331);
        float v476 = mad(v475, v459, v355);
        float v477 = (v238 ? v476 : 0.0f);
        int v478 = int(uint(3) & uint(v299));
        int v479 = (v238 ? v478 : v361);
        int v480 = int(uint(v452) & uint(255));
        float v481 = float(uint(v480));
        float v482 = asfloat(v452);
        float v483 = (v238 ? v481 : v482);
        bool v484 = (1 == v465);
        float v485 = mad(v433, v433, v474);
        float v486 = (v238 ? v485 : 0.0f);
        float v487 = asfloat(v341);
        float v488 = mad(v487, v459, v351);
        float v489 = (v238 ? v488 : 0.0f);
        float v490 = asfloat(v336);
        float v491 = mad(v490, v459, v463);
        float v492 = (v238 ? v491 : v394);
        float v493 = (v477 * v472);
        bool v494 = (v477 == 0.0f);
        v495 = (v472 == 0.0f);
        bool v496 = (v494 || v495);
        float v497 = (v496 ? 0.0f : v493);
        v498 = (v238 ? v497 : 0.0f);
        int v499 = (v238 ? 1 : v442);
        float v500 = rsqrt(v486);
        float v501 = (v238 ? v500 : 0.0f);
        float v502 = (v489 * v472);
        bool v503 = (v489 == 0.0f);
        bool v504 = (v503 || v495);
        float v505 = (v504 ? 0.0f : v502);
        v506 = asfloat(v465);
        v507 = (v238 ? v505 : v506);
        float v508 = (v238 ? v312 : 0.0f);
        float v509 = (v396 * v508);
        bool v510 = (v508 == 0.0f);
        bool v511 = (v399 || v510);
        float v512 = (v511 ? 0.0f : v509);
        v513 = (v238 ? v512 : 0.0f);
        v514 = asint(v513);
        float v515 = (v492 * v472);
        bool v516 = (v492 == 0.0f);
        bool v517 = (v516 || v495);
        float v518 = (v517 ? 0.0f : v515);
        v519 = (v238 ? v518 : 0.0f);
        v520 = (1 == v479);
        bool v521 = (v484 && v238);
        int v522 = (v521 ? 0 : 1065353216);
        v523 = (v238 ? v522 : 0);
        float v524 = (asfloat(0x3d888889u) * v483);
        v525 = (v238 ? v524 : 0.0f);
        v526 = asint(v525);
        float v527 = (v501 * v433);
        bool v528 = (v501 == 0.0f);
        bool v529 = (v433 == 0.0f);
        bool v530 = (v528 || v529);
        float v531 = (v530 ? 0.0f : v527);
        v532 = (v238 ? v531 : 0.0f);
        float v533 = (v445 * v501);
        bool v534 = (v445 == 0.0f);
        bool v535 = (v534 || v528);
        float v536 = (v535 ? 0.0f : v533);
        v537 = (v238 ? v536 : 0.0f);
        float v538 = (v456 * v501);
        bool v539 = (v456 == 0.0f);
        bool v540 = (v539 || v528);
        float v541 = (v540 ? 0.0f : v538);
        v542 = (v238 ? v541 : 0.0f);
        v543 = asint(v542);
        bool v544 = (1 != v479);
        bool v545 = (v544 && v238);
        int v546 = (v545 ? 2 : v499);
        bool v547 = (2 != v422);
        bool v548 = (v547 && v545);
        int v549 = int(uint(v299) >> (uint(6) & 31u));
        int v550 = (v548 ? v549 : v479);
        bool v551 = (3 == v422);
        int v552 = int(uint(1) & uint(v550));
        int v553 = (v548 ? v552 : v479);
        bool v554 = (1 == v553);
        bool v555 = (v554 || v551);
        bool v556 = (v548 && v555);
        int v557 = (v556 ? 3 : 0);
        v558 = (v548 ? v557 : v546);
        int v559 = int(uint(76) + uint(v326));
        int4 v560 = _sload4(int4(asint(_h_10_323.Load2(uint(v559))), 0, 0));
        int v561 = v560.x;
        int v562 = v560.y;
        int v563 = int(uint(v32) + uint(32));
        int4 v564 = _sload4(asint(_h_0_35.Load4(uint(v563))));
        int v565 = v564.x;
        v566 = v564.w;
        v567 = (v238 ? 1065353216 : 0);
        int v568 = int(reversebits(uint(1)));
        v569 = (v238 ? v568 : 0);
        v570 = (v238 ? 1 : 0);
        int v571 = int(uint(v50) + uint(2080));
        int v572 = int(uint(v571) >> (uint(5) & 31u));
        int v573 = int(uint(v572) << (uint(2) & 31u));
        int4 v574 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v573)))), 0, 0, 0);
        int v575 = v574.x;
        int v576 = int(uint(v575) & uint(-805306369));
        int v577 = int(min(uint(v576), NULL_SLOT));
        Texture2D<float4> _h_10_579 = ResourceDescriptorHeap[uint(v577)];
        float4 v582 = _h_10_579.SampleLevel(_s0, float2(v180, v186), 0.0f);
        float v583 = v582.x;
        float v584 = v582.y;
        bool v585 = (v565 == 0);
        float v586 = asfloat(v561);
        float v587 = (v238 ? v583 : 0.0f);
        float v588 = mad(v586, v587, v180);
        v589 = (v238 ? v588 : v417);
        float v590 = asfloat(v562);
        float v591 = (v238 ? v584 : v482);
        float v592 = mad(v590, v591, v186);
        v593 = (v238 ? v592 : 0.0f);
        float v594 = mad(v42, v589, -0.5f);
        float v595 = asfloat(v553);
        v596 = (v238 ? v594 : v595);
        float v597 = mad(v44, v593, -0.5f);
        v598 = (v238 ? v597 : v394);
        float v599 = floor(v596);
        float v600 = (v238 ? v599 : v482);
        float v601 = floor(v598);
        float v602 = (v238 ? v601 : 0.0f);
        float v603 = (1.0f + v600);
        float v604 = (v238 ? v603 : v482);
        float v605 = (1.0f + v602);
        float v606 = (v238 ? v605 : 0.0f);
        v607 = asint(v606);
        float v608 = (v173 * v604);
        bool v609 = (v604 == 0.0f);
        bool v610 = (v175 || v609);
        float v611 = (v610 ? 0.0f : v608);
        v612 = (v238 ? v611 : v482);
        v613 = asint(v612);
        float v614 = (v181 * v606);
        bool v615 = (v181 == 0.0f);
        bool v616 = (v606 == 0.0f);
        bool v617 = (v615 || v616);
        float v618 = (v617 ? 0.0f : v614);
        v619 = (v238 ? v618 : 0.0f);
        v620 = asint(v619);
        if (v585)
        {
            _act_1869 = true;
        }
        else
        {
            _act_621 = true;
        }
    }
    if (_act_621)
    {
        float v622 = mad(v589, 2.0f, -1.0f);
        float v623 = (v238 ? v622 : 0.0f);
        int v624 = asint(v623);
        float v625 = mad(v593, -2.0f, 1.0f);
        float v626 = (v238 ? v625 : 0.0f);
        int v627 = asint(v626);
        float v628 = abs(v623);
        bool v629 = (v628 < 1.0f);
        float v630 = abs(v626);
        bool v631 = (v630 < 1.0f);
        int v632 = (v238 ? 0 : v627);
        int v633 = (v238 ? 0 : v624);
        bool v634 = (!v629);
        bool v635 = (v634 || v235);
        bool v636 = (!v631);
        bool v637 = (v636 || v635);
        if (v637)
        {
            int _phi_1847_1848 = v633;
            int _phi_1847_1849 = v514;
            int _phi_1847_1850 = v404;
            int _phi_1847_1851 = v411;
            int _phi_1847_1852 = v632;
            float _phi_1847_1853 = v180;
            float _phi_1847_1854 = v186;
            int _phi_1847_1855 = v299;
            int _phi_1847_1856 = v526;
            int _phi_1847_1857 = v422;
            float _phi_1847_1858 = 0.0f;
            int _phi_1847_1859 = v523;
            float _phi_1847_1860 = v424;
            float _phi_1847_1861 = 0.0f;
            float _phi_1847_1862 = 0.0f;
            int _phi_1847_1863 = v567;
            int _phi_1847_1864 = v570;
            int _phi_1847_1865 = 0;
            int _phi_1847_1866 = 0;
            int _phi_1847_1867 = v569;
            float _phi_1847_1868 = 0.0f;
            v1848 = _phi_1847_1848;
            v1849 = _phi_1847_1849;
            v1850 = _phi_1847_1850;
            v1851 = _phi_1847_1851;
            v1852 = _phi_1847_1852;
            v1853 = _phi_1847_1853;
            v1854 = _phi_1847_1854;
            v1855 = _phi_1847_1855;
            v1856 = _phi_1847_1856;
            v1857 = _phi_1847_1857;
            v1858 = _phi_1847_1858;
            v1859 = _phi_1847_1859;
            v1860 = _phi_1847_1860;
            v1861 = _phi_1847_1861;
            v1862 = _phi_1847_1862;
            v1863 = _phi_1847_1863;
            v1864 = _phi_1847_1864;
            v1865 = _phi_1847_1865;
            v1866 = _phi_1847_1866;
            v1867 = _phi_1847_1867;
            v1868 = _phi_1847_1868;
            _act_1847 = true;
        }
        else
        {
            _act_638 = true;
        }
    }
    if (_act_638)
    {
        float v639 = (-0.5f + v589);
        int v640 = int(uint(v14) + uint(32));
        int v641 = int(uint(v640) >> (uint(5) & 31u));
        int v642 = int(uint(v641) << (uint(2) & 31u));
        int4 v643 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v642)))), 0, 0, 0);
        int v644 = v643.x;
        int v645 = int(uint(v644) & uint(-805306369));
        int v646 = int(min(uint(v645), NULL_SLOT));
        Texture2D<float4> _h_12_648 = ResourceDescriptorHeap[uint(v646)];
        float4 v649 = _h_12_648.GatherRed(_s0, float2(v612, v619));
        float v650 = v649.x;
        int v651 = asint(v650);
        float v652 = v649.y;
        int v653 = asint(v652);
        float v654 = v649.z;
        int v655 = asint(v654);
        float v656 = v649.w;
        int v657 = asint(v656);
        int v658 = int(uint(v14) + uint(448));
        int v659 = int(uint(v658) >> (uint(5) & 31u));
        int v660 = int(uint(v659) << (uint(2) & 31u));
        int4 v661 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v660)))), 0, 0, 0);
        int v662 = v661.x;
        int v663 = int(uint(v662) & uint(-805306369));
        int v664 = int(min(uint(v663), NULL_SLOT));
        Texture2D<float4> _h_12_666 = ResourceDescriptorHeap[uint(v664)];
        float4 v667 = _h_12_666.GatherRed(_s0, float2(v612, v619));
        v668 = v667.x;
        v669 = v667.y;
        v670 = v667.z;
        v671 = v667.w;
        float4 v672 = _h_12_666.GatherGreen(_s0, float2(v612, v619));
        v673 = v672.x;
        v674 = v672.y;
        v675 = v672.z;
        v676 = v672.w;
        int v677 = int(uint(v14) + uint(128));
        int v678 = int(uint(v677) >> (uint(5) & 31u));
        int v679 = int(uint(v678) << (uint(2) & 31u));
        int4 v680 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v679)))), 0, 0, 0);
        int v681 = v680.x;
        int v682 = int(uint(v681) & uint(-805306369));
        int v683 = int(min(uint(v682), NULL_SLOT));
        Texture2D<float4> _h_12_685 = ResourceDescriptorHeap[uint(v683)];
        float4 v686 = _h_12_685.GatherRed(_s0, float2(v612, v619));
        float v687 = v686.x;
        v688 = asint(v687);
        float v689 = v686.y;
        v690 = asint(v689);
        float v691 = v686.z;
        v692 = asint(v691);
        float v693 = v686.w;
        v694 = asint(v693);
        int v695 = int(uint(v14) + uint(864));
        int v696 = int(uint(v695) >> (uint(5) & 31u));
        int v697 = int(uint(v696) << (uint(2) & 31u));
        int4 v698 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v697)))), 0, 0, 0);
        int v699 = v698.x;
        bool v700 = (v699 < 0);
        int v701 = int(uint(v699) & uint(268435455));
        int v702 = (v700 ? int(HEAP_VIEW_SLOT) : v701);
        int v703 = int(uint(v699) << (uint(4) & 31u));
        int v704 = (v700 ? v703 : 0);
        int v705 = int(min(uint(v702), NULL_SLOT));
        int v708 = int(uint(v704) + uint(416));
        ByteAddressBuffer _h_12_707 = ResourceDescriptorHeap[uint(v705)];
        int4 v709 = _sload4(asint(_h_12_707.Load4(uint(v708))));
        int v710 = v709.x;
        int v711 = v709.y;
        int v712 = v709.w;
        int v713 = int(uint(v704) + uint(432));
        int4 v714 = _sload4(asint(_h_12_707.Load4(uint(v713))));
        int v715 = v714.x;
        int v716 = v714.y;
        int v717 = v714.w;
        int v718 = int(uint(v704) + uint(448));
        int4 v719 = _sload4(asint(_h_12_707.Load4(uint(v718))));
        int v720 = v719.x;
        int v721 = v719.y;
        int v722 = v719.w;
        int v723 = int(uint(v704) + uint(464));
        int4 v724 = _sload4(asint(_h_12_707.Load4(uint(v723))));
        int v725 = v724.x;
        int v726 = v724.y;
        int v727 = v724.w;
        float v728 = asfloat(v712);
        float v729 = (v728 * v498);
        bool v730 = (v728 == 0.0f);
        bool v731 = (v498 == 0.0f);
        bool v732 = (v730 || v731);
        float v733 = (v732 ? 0.0f : v729);
        float v734 = asfloat(v711);
        float v735 = (v734 * v498);
        bool v736 = (v734 == 0.0f);
        bool v737 = (v736 || v731);
        float v738 = (v737 ? 0.0f : v735);
        float v739 = asfloat(v710);
        float v740 = (v739 * v498);
        bool v741 = (v739 == 0.0f);
        bool v742 = (v741 || v731);
        float v743 = (v742 ? 0.0f : v740);
        float v744 = asfloat(v717);
        float v745 = mad(v744, v519, v733);
        float v746 = asfloat(v716);
        float v747 = mad(v746, v519, v738);
        float v748 = asfloat(v715);
        float v749 = mad(v748, v519, v743);
        float v750 = asfloat(v722);
        float v751 = mad(v750, v507, v745);
        float v752 = asfloat(v721);
        float v753 = mad(v752, v507, v747);
        float v754 = asfloat(v720);
        float v755 = mad(v754, v507, v749);
        float v756 = asfloat(v727);
        float v757 = (v756 + v751);
        float v758 = asfloat(v726);
        float v759 = (v758 + v753);
        float v760 = asfloat(v725);
        float v761 = (v760 + v755);
        float v762 = (1.0f / v757);
        float v763 = (v759 * v762);
        bool v764 = (v759 == 0.0f);
        bool v765 = (v762 == 0.0f);
        bool v766 = (v764 || v765);
        float v767 = (v766 ? 0.0f : v763);
        float v768 = (v761 * v762);
        bool v769 = (v761 == 0.0f);
        bool v770 = (v769 || v765);
        float v771 = (v770 ? 0.0f : v768);
        float v772 = mad(v767, -0.5f, 0.5f);
        float v773 = mad(-0.5f, v771, v639);
        float v774 = (v593 - v772);
        float v775 = (v773 * v773);
        v776 = frac(v598);
        float v777 = mad(v774, v774, v775);
        v778 = sqrt(v777);
        int v779 = int(uint(2147483647) & uint(v657));
        int v780 = int(uint(2147483647) & uint(v655));
        int v781 = int(uint(2147483647) & uint(v651));
        v782 = frac(v596);
        v783 = int(uint(2147483647) & uint(v653));
        float v784 = (asfloat(0x4479ffffu) * v778);
        v785 = saturate(v784);
        v786 = asfloat(v779);
        v787 = asfloat(v780);
        v788 = asfloat(v781);
        float v789 = max(v786, v787);
        float v790 = max(v789, v788);
        float v791 = abs(v652);
        v792 = max(v790, v791);
        v793 = (0.5f < v785);
        if (v793)
        {
            _act_794 = true;
        }
        else
        {
            int _phi_798_799 = 0;
            v799 = _phi_798_799;
            _act_798 = true;
        }
    }
    if (_act_794)
    {
        int v795 = int(uint(v32) + uint(256));
        int4 v796 = _sload4(asint(_h_0_35.Load4(uint(v795))));
        int v797 = v796.z;
        int _phi_798_799 = v797;
        v799 = _phi_798_799;
        _act_798 = true;
    }
    if (_act_798)
    {
        if (v793)
        {
            int _phi_804_805 = v799;
            v805 = _phi_804_805;
            _act_804 = true;
        }
        else
        {
            _act_800 = true;
        }
    }
    if (_act_800)
    {
        int v801 = int(uint(v32) + uint(112));
        int4 v802 = _sload4(asint(_h_0_35.Load4(uint(v801))));
        int v803 = v802.w;
        int _phi_804_805 = v803;
        v805 = _phi_804_805;
        _act_804 = true;
    }
    if (_act_804)
    {
        int v806 = int(uint(v32) + uint(128));
        int4 v807 = _sload4(asint(_h_0_35.Load4(uint(v806))));
        v808 = v807.y;
        v809 = v807.z;
        int v810 = v807.w;
        v811 = int(v596);
        v812 = int(v598);
        v813 = int(v43);
        float v814 = (asfloat(0x437a0000u) * v778);
        float v815 = saturate(v814);
        v816 = int(v45);
        int v817 = int(uint(v811) | uint(v812));
        v818 = (v813 <= v811);
        v819 = (v816 <= v812);
        v820 = (1.0f - v782);
        bool v821 = (0 > v817);
        v822 = (1.0f - v776);
        bool v823 = (0.0f == v786);
        float v824 = (v820 * v776);
        v825 = (v820 == 0.0f);
        bool v826 = (v776 == 0.0f);
        bool v827 = (v825 || v826);
        v828 = (v827 ? 0.0f : v824);
        float v829 = (v822 * v782);
        v830 = (v822 == 0.0f);
        bool v831 = (v782 == 0.0f);
        bool v832 = (v830 || v831);
        v833 = (v832 ? 0.0f : v829);
        v834 = asfloat(v810);
        float v835 = (v834 * v815);
        bool v836 = (v815 == 0.0f);
        v837 = (v836 ? 0.0f : v835);
        float v838 = (v776 * v782);
        bool v839 = (v826 || v831);
        v840 = (v839 ? 0.0f : v838);
        bool v841 = (v819 || v818);
        bool v842 = (v821 || v841);
        bool v843 = (v823 || v842);
        if (v843)
        {
            int _phi_962_963 = 0;
            float _phi_962_964 = 0.0f;
            float _phi_962_965 = 0.0f;
            float _phi_962_966 = 0.0f;
            float _phi_962_967 = 0.0f;
            v963 = _phi_962_963;
            v964 = _phi_962_964;
            v965 = _phi_962_965;
            v966 = _phi_962_966;
            v967 = _phi_962_967;
            _act_962 = true;
        }
        else
        {
            _act_844 = true;
        }
    }
    if (_act_844)
    {
        int v845 = int(uint(v32) + uint(256));
        int4 v846 = _sload4(asint(_h_0_35.Load4(uint(v845))));
        int v847 = v846.w;
        float v848 = max(asfloat(0x3727c5acu), v472);
        float v849 = (v786 - v472);
        int v850 = int(uint(v694) >> (uint(6) & 31u));
        float v851 = (1.0f / v848);
        float v852 = asfloat(v847);
        float v853 = (v852 + v849);
        float v854 = abs(v849);
        float v855 = (v854 * v851);
        bool v856 = (v851 == 0.0f);
        float v857 = (v856 ? 0.0f : v855);
        bool v858 = (v834 <= 0.0f);
        float v859 = abs(v853);
        float v860 = (v859 * v851);
        float v861 = (v856 ? 0.0f : v860);
        int v862 = int(uint(v694) >> (uint(4) & 31u));
        int v863 = int(uint(v862) & uint(3));
        v864 = (v850 == v558);
        v865 = int(uint(15) & uint(v694));
        v866 = min(v857, v861);
        int v867 = int(uint(v863) & uint(255));
        float v868 = float(uint(v867));
        float v869 = (v822 * v820);
        bool v870 = (v830 || v825);
        v871 = (v870 ? 0.0f : v869);
        float v872 = asfloat(v805);
        float v873 = (v866 * v872);
        bool v874 = (v866 == 0.0f);
        bool v875 = (v872 == 0.0f);
        bool v876 = (v874 || v875);
        float v877 = (v876 ? 0.0f : v873);
        v878 = saturate(v877);
        int v879 = asint(v878);
        v880 = (asfloat(0x3eaaaaabu) * v868);
        int v881 = (v864 ? v879 : 1065353216);
        if (v858)
        {
            float _phi_939_940 = 0.0f;
            int _phi_939_941 = v881;
            v940 = _phi_939_940;
            v941 = _phi_939_941;
            _act_939 = true;
        }
        else
        {
            _act_882 = true;
        }
    }
    if (_act_882)
    {
        float v883 = mad(v671, 2.0f, -1.0f);
        float v884 = mad(v676, 2.0f, -1.0f);
        float v885 = abs(v883);
        float v886 = (1.0f - v885);
        bool v887 = (0.0f <= v884);
        float v888 = abs(v884);
        float v889 = (v886 - v888);
        float v890 = (asfloat(0x80000000u) - v889);
        float v891 = max(v890, v890);
        float v892 = saturate(v891);
        float v893 = (asfloat(0x80000000u) - v892);
        float v894 = (v887 ? v893 : v892);
        bool v895 = (0.0f <= v883);
        float v896 = (v894 + v884);
        float v897 = (v895 ? v893 : v892);
        float v898 = (v897 + v883);
        float v899 = (v896 * v896);
        float v900 = mad(v898, v898, v899);
        float v901 = mad(v889, v889, v900);
        float v902 = rsqrt(v901);
        float v903 = (v896 * v902);
        bool v904 = (v896 == 0.0f);
        bool v905 = (v902 == 0.0f);
        bool v906 = (v904 || v905);
        float v907 = (v906 ? 0.0f : v903);
        float v908 = (v898 * v902);
        bool v909 = (v898 == 0.0f);
        bool v910 = (v909 || v905);
        float v911 = (v910 ? 0.0f : v908);
        float v912 = (v907 * v537);
        bool v913 = (v907 == 0.0f);
        bool v914 = (v537 == 0.0f);
        bool v915 = (v913 || v914);
        float v916 = (v915 ? 0.0f : v912);
        float v917 = (v902 * v889);
        bool v918 = (v889 == 0.0f);
        bool v919 = (v905 || v918);
        float v920 = (v919 ? 0.0f : v917);
        int v921 = int(uint(-1) + uint(v558));
        float v922 = mad(v911, v542, v916);
        float v923 = mad(v920, v532, v922);
        bool v924 = (uint(2) > uint(v921));
        float v925 = (asfloat(0x3c23d70au) - v837);
        float v926 = (v924 ? v925 : v920);
        float v927 = (v926 + v923);
        float v928 = (v924 ? v927 : v920);
        float v929 = (asfloat(0x42c80000u) * v928);
        float v930 = (v924 ? v929 : v920);
        float v931 = max(v930, 0.0f);
        float v932 = saturate(v931);
        float v933 = (v924 ? v932 : 1.0f);
        bool v934 = (asfloat(0x3f400000u) > v923);
        float v935 = (v864 ? v878 : 1.0f);
        float v936 = (v934 ? 1.0f : 0.0f);
        float v937 = max(v935, v936);
        int v938 = asint(v937);
        float _phi_939_940 = v933;
        int _phi_939_941 = v938;
        v940 = _phi_939_940;
        v941 = _phi_939_941;
        _act_939 = true;
    }
    if (_act_939)
    {
        float v942 = (asfloat(0x42800000u) * v866);
        float v943 = saturate(v942);
        float v944 = asfloat(v941);
        float v945 = (1.0f - v944);
        float v946 = (-0.5f * v943);
        float v947 = (v871 * v945);
        bool v948 = (v871 == 0.0f);
        bool v949 = (v945 == 0.0f);
        bool v950 = (v948 || v949);
        float v951 = (v950 ? 0.0f : v947);
        int v952 = asint(v951);
        int v953 = int(uint(v865) & uint(255));
        float v954 = float(uint(v953));
        float v955 = mad(v946, v785, 1.0f);
        float v956 = (v951 * v954);
        bool v957 = (v954 == 0.0f);
        float v958 = (v957 ? 0.0f : v956);
        float v959 = (v955 * v951);
        bool v960 = (v955 == 0.0f);
        float v961 = (v960 ? 0.0f : v959);
        int _phi_962_963 = v952;
        float _phi_962_964 = v880;
        float _phi_962_965 = v940;
        float _phi_962_966 = v958;
        float _phi_962_967 = v961;
        v963 = _phi_962_963;
        v964 = _phi_962_964;
        v965 = _phi_962_965;
        v966 = _phi_962_966;
        v967 = _phi_962_967;
        _act_962 = true;
    }
    if (_act_962)
    {
        v968 = int(uint(1) + uint(v811));
        bool v969 = (0.0f == v787);
        int v970 = int(uint(v968) | uint(v812));
        v971 = (v813 <= v968);
        bool v972 = (0 > v970);
        bool v973 = (v969 || v819);
        bool v974 = (v971 || v973);
        bool v975 = (v972 || v974);
        if (v975)
        {
            float _phi_1089_1090 = 0.0f;
            float _phi_1089_1091 = 0.0f;
            int _phi_1089_1092 = v963;
            float _phi_1089_1093 = v965;
            float _phi_1089_1094 = v966;
            float _phi_1089_1095 = v967;
            v1090 = _phi_1089_1090;
            v1091 = _phi_1089_1091;
            v1092 = _phi_1089_1092;
            v1093 = _phi_1089_1093;
            v1094 = _phi_1089_1094;
            v1095 = _phi_1089_1095;
            _act_1089 = true;
        }
        else
        {
            _act_976 = true;
        }
    }
    if (_act_976)
    {
        int v977 = int(uint(v32) + uint(256));
        int4 v978 = _sload4(asint(_h_0_35.Load4(uint(v977))));
        int v979 = v978.w;
        float v980 = max(asfloat(0x3727c5acu), v472);
        float v981 = (v787 - v472);
        int v982 = int(uint(v692) >> (uint(6) & 31u));
        float v983 = (1.0f / v980);
        v984 = (v982 == v558);
        float v985 = asfloat(v979);
        float v986 = (v985 + v981);
        float v987 = abs(v981);
        float v988 = (v987 * v983);
        bool v989 = (v983 == 0.0f);
        float v990 = (v989 ? 0.0f : v988);
        bool v991 = (v834 <= 0.0f);
        float v992 = abs(v986);
        float v993 = (v992 * v983);
        float v994 = (v989 ? 0.0f : v993);
        int v995 = int(uint(v692) >> (uint(4) & 31u));
        int v996 = int(uint(v995) & uint(3));
        v997 = min(v990, v994);
        int v998 = int(uint(v996) & uint(255));
        float v999 = float(uint(v998));
        v1000 = int(uint(15) & uint(v692));
        float v1001 = asfloat(v805);
        float v1002 = (v997 * v1001);
        bool v1003 = (v997 == 0.0f);
        bool v1004 = (v1001 == 0.0f);
        bool v1005 = (v1003 || v1004);
        float v1006 = (v1005 ? 0.0f : v1002);
        v1007 = saturate(v1006);
        int v1008 = asint(v1007);
        v1009 = (asfloat(0x3eaaaaabu) * v999);
        int v1010 = (v984 ? v1008 : 1065353216);
        if (v991)
        {
            int _phi_1068_1069 = v1010;
            float _phi_1068_1070 = v965;
            v1069 = _phi_1068_1069;
            v1070 = _phi_1068_1070;
            _act_1068 = true;
        }
        else
        {
            _act_1011 = true;
        }
    }
    if (_act_1011)
    {
        float v1012 = mad(v670, 2.0f, -1.0f);
        float v1013 = mad(v675, 2.0f, -1.0f);
        float v1014 = abs(v1012);
        float v1015 = (1.0f - v1014);
        bool v1016 = (0.0f <= v1013);
        float v1017 = abs(v1013);
        float v1018 = (v1015 - v1017);
        float v1019 = (asfloat(0x80000000u) - v1018);
        float v1020 = max(v1019, v1019);
        float v1021 = saturate(v1020);
        float v1022 = (asfloat(0x80000000u) - v1021);
        float v1023 = (v1016 ? v1022 : v1021);
        bool v1024 = (0.0f <= v1012);
        float v1025 = (v1023 + v1013);
        float v1026 = (v1024 ? v1022 : v1021);
        float v1027 = (v1026 + v1012);
        float v1028 = (v1025 * v1025);
        float v1029 = mad(v1027, v1027, v1028);
        float v1030 = mad(v1018, v1018, v1029);
        float v1031 = rsqrt(v1030);
        float v1032 = (v1025 * v1031);
        bool v1033 = (v1025 == 0.0f);
        bool v1034 = (v1031 == 0.0f);
        bool v1035 = (v1033 || v1034);
        float v1036 = (v1035 ? 0.0f : v1032);
        float v1037 = (v1027 * v1031);
        bool v1038 = (v1027 == 0.0f);
        bool v1039 = (v1038 || v1034);
        float v1040 = (v1039 ? 0.0f : v1037);
        float v1041 = (v1036 * v537);
        bool v1042 = (v1036 == 0.0f);
        bool v1043 = (v537 == 0.0f);
        bool v1044 = (v1042 || v1043);
        float v1045 = (v1044 ? 0.0f : v1041);
        float v1046 = (v1031 * v1018);
        bool v1047 = (v1018 == 0.0f);
        bool v1048 = (v1034 || v1047);
        float v1049 = (v1048 ? 0.0f : v1046);
        int v1050 = int(uint(-1) + uint(v558));
        float v1051 = mad(v1040, v542, v1045);
        float v1052 = mad(v1049, v532, v1051);
        bool v1053 = (uint(2) > uint(v1050));
        float v1054 = (asfloat(0x3c23d70au) - v837);
        float v1055 = (v1053 ? v1054 : 1.0f);
        float v1056 = (v1055 + v1052);
        float v1057 = (v1053 ? v1056 : 1.0f);
        float v1058 = (asfloat(0x42c80000u) * v1057);
        float v1059 = saturate(v1058);
        float v1060 = (v1053 ? v1059 : 1.0f);
        float v1061 = max(v965, v1060);
        float v1062 = (v1053 ? v1061 : 1.0f);
        bool v1063 = (asfloat(0x3f400000u) > v1052);
        float v1064 = (v984 ? v1007 : 1.0f);
        float v1065 = (v1063 ? 1.0f : 0.0f);
        float v1066 = max(v1064, v1065);
        int v1067 = asint(v1066);
        int _phi_1068_1069 = v1067;
        float _phi_1068_1070 = v1062;
        v1069 = _phi_1068_1069;
        v1070 = _phi_1068_1070;
        _act_1068 = true;
    }
    if (_act_1068)
    {
        float v1071 = (asfloat(0x42800000u) * v997);
        float v1072 = saturate(v1071);
        float v1073 = asfloat(v1069);
        float v1074 = (1.0f - v1073);
        int v1075 = int(uint(v1000) & uint(255));
        float v1076 = float(uint(v1075));
        float v1077 = (-0.5f * v1072);
        float v1078 = (v833 * v1074);
        bool v1079 = (v833 == 0.0f);
        bool v1080 = (v1074 == 0.0f);
        bool v1081 = (v1079 || v1080);
        float v1082 = (v1081 ? 0.0f : v1078);
        float v1083 = asfloat(v963);
        float v1084 = mad(v833, v1074, v1083);
        int v1085 = asint(v1084);
        float v1086 = mad(v1077, v785, 1.0f);
        float v1087 = mad(v1082, v1076, v966);
        float v1088 = mad(v1086, v1082, v967);
        float _phi_1089_1090 = v1082;
        float _phi_1089_1091 = v1009;
        int _phi_1089_1092 = v1085;
        float _phi_1089_1093 = v1070;
        float _phi_1089_1094 = v1087;
        float _phi_1089_1095 = v1088;
        v1090 = _phi_1089_1090;
        v1091 = _phi_1089_1091;
        v1092 = _phi_1089_1092;
        v1093 = _phi_1089_1093;
        v1094 = _phi_1089_1094;
        v1095 = _phi_1089_1095;
        _act_1089 = true;
    }
    if (_act_1089)
    {
        v1096 = int(uint(1) + uint(v812));
        bool v1097 = (0.0f == v788);
        int v1098 = int(uint(v1096) | uint(v811));
        v1099 = (v816 <= v1096);
        bool v1100 = (0 > v1098);
        bool v1101 = (v1097 || v818);
        bool v1102 = (v1099 || v1101);
        bool v1103 = (v1100 || v1102);
        if (v1103)
        {
            float _phi_1219_1220 = 0.0f;
            int _phi_1219_1221 = 0;
            int _phi_1219_1222 = v1092;
            int _phi_1219_1223 = v688;
            float _phi_1219_1224 = v1093;
            float _phi_1219_1225 = v1094;
            float _phi_1219_1226 = v1095;
            v1220 = _phi_1219_1220;
            v1221 = _phi_1219_1221;
            v1222 = _phi_1219_1222;
            v1223 = _phi_1219_1223;
            v1224 = _phi_1219_1224;
            v1225 = _phi_1219_1225;
            v1226 = _phi_1219_1226;
            _act_1219 = true;
        }
        else
        {
            _act_1104 = true;
        }
    }
    if (_act_1104)
    {
        int v1105 = int(uint(v32) + uint(256));
        int4 v1106 = _sload4(asint(_h_0_35.Load4(uint(v1105))));
        int v1107 = v1106.w;
        float v1108 = max(asfloat(0x3727c5acu), v472);
        float v1109 = (v788 - v472);
        float v1110 = (1.0f / v1108);
        float v1111 = asfloat(v1107);
        float v1112 = (v1111 + v1109);
        float v1113 = abs(v1109);
        float v1114 = (v1113 * v1110);
        bool v1115 = (v1110 == 0.0f);
        float v1116 = (v1115 ? 0.0f : v1114);
        bool v1117 = (v834 <= 0.0f);
        float v1118 = abs(v1112);
        float v1119 = (v1118 * v1110);
        float v1120 = (v1115 ? 0.0f : v1119);
        int v1121 = int(uint(v688) >> (uint(4) & 31u));
        int v1122 = int(uint(v1121) & uint(3));
        v1123 = min(v1116, v1120);
        int v1124 = int(uint(v1122) & uint(255));
        float v1125 = float(uint(v1124));
        int v1126 = int(uint(v688) >> (uint(6) & 31u));
        v1127 = int(uint(15) & uint(v688));
        float v1128 = asfloat(v805);
        float v1129 = (v1123 * v1128);
        bool v1130 = (v1123 == 0.0f);
        bool v1131 = (v1128 == 0.0f);
        bool v1132 = (v1130 || v1131);
        float v1133 = (v1132 ? 0.0f : v1129);
        v1134 = saturate(v1133);
        int v1135 = asint(v1134);
        float v1136 = (asfloat(0x3eaaaaabu) * v1125);
        v1137 = asint(v1136);
        v1138 = (v1126 == v558);
        int v1139 = (v1138 ? v1135 : 1065353216);
        if (v1117)
        {
            int _phi_1197_1198 = v1139;
            float _phi_1197_1199 = v1093;
            v1198 = _phi_1197_1198;
            v1199 = _phi_1197_1199;
            _act_1197 = true;
        }
        else
        {
            _act_1140 = true;
        }
    }
    if (_act_1140)
    {
        float v1141 = mad(v668, 2.0f, -1.0f);
        float v1142 = mad(v673, 2.0f, -1.0f);
        float v1143 = abs(v1141);
        float v1144 = (1.0f - v1143);
        bool v1145 = (0.0f <= v1142);
        float v1146 = abs(v1142);
        float v1147 = (v1144 - v1146);
        float v1148 = (asfloat(0x80000000u) - v1147);
        float v1149 = max(v1148, v1148);
        float v1150 = saturate(v1149);
        float v1151 = (asfloat(0x80000000u) - v1150);
        float v1152 = (v1145 ? v1151 : v1150);
        bool v1153 = (0.0f <= v1141);
        float v1154 = (v1152 + v1142);
        float v1155 = (v1153 ? v1151 : v1150);
        float v1156 = (v1155 + v1141);
        float v1157 = (v1154 * v1154);
        float v1158 = mad(v1156, v1156, v1157);
        float v1159 = mad(v1147, v1147, v1158);
        float v1160 = rsqrt(v1159);
        float v1161 = (v1154 * v1160);
        bool v1162 = (v1154 == 0.0f);
        bool v1163 = (v1160 == 0.0f);
        bool v1164 = (v1162 || v1163);
        float v1165 = (v1164 ? 0.0f : v1161);
        float v1166 = (v1156 * v1160);
        bool v1167 = (v1156 == 0.0f);
        bool v1168 = (v1167 || v1163);
        float v1169 = (v1168 ? 0.0f : v1166);
        float v1170 = (v1165 * v537);
        bool v1171 = (v1165 == 0.0f);
        bool v1172 = (v537 == 0.0f);
        bool v1173 = (v1171 || v1172);
        float v1174 = (v1173 ? 0.0f : v1170);
        float v1175 = (v1160 * v1147);
        bool v1176 = (v1147 == 0.0f);
        bool v1177 = (v1163 || v1176);
        float v1178 = (v1177 ? 0.0f : v1175);
        int v1179 = int(uint(-1) + uint(v558));
        float v1180 = mad(v1169, v542, v1174);
        float v1181 = mad(v1178, v532, v1180);
        bool v1182 = (uint(2) > uint(v1179));
        float v1183 = (asfloat(0x3c23d70au) - v837);
        float v1184 = (v1182 ? v1183 : 1.0f);
        float v1185 = (v1184 + v1181);
        float v1186 = (v1182 ? v1185 : 1.0f);
        float v1187 = (asfloat(0x42c80000u) * v1186);
        float v1188 = saturate(v1187);
        float v1189 = (v1182 ? v1188 : 1.0f);
        float v1190 = max(v1093, v1189);
        float v1191 = (v1182 ? v1190 : 1.0f);
        bool v1192 = (asfloat(0x3f400000u) > v1181);
        float v1193 = (v1138 ? v1134 : 1.0f);
        float v1194 = (v1192 ? 1.0f : 0.0f);
        float v1195 = max(v1193, v1194);
        int v1196 = asint(v1195);
        int _phi_1197_1198 = v1196;
        float _phi_1197_1199 = v1191;
        v1198 = _phi_1197_1198;
        v1199 = _phi_1197_1199;
        _act_1197 = true;
    }
    if (_act_1197)
    {
        float v1200 = (asfloat(0x42800000u) * v1123);
        float v1201 = saturate(v1200);
        float v1202 = asfloat(v1198);
        float v1203 = (1.0f - v1202);
        int v1204 = int(uint(v1127) & uint(255));
        float v1205 = float(uint(v1204));
        int v1206 = asint(v1205);
        float v1207 = (-0.5f * v1201);
        float v1208 = (v828 * v1203);
        bool v1209 = (v828 == 0.0f);
        bool v1210 = (v1203 == 0.0f);
        bool v1211 = (v1209 || v1210);
        float v1212 = (v1211 ? 0.0f : v1208);
        float v1213 = asfloat(v1092);
        float v1214 = mad(v828, v1203, v1213);
        int v1215 = asint(v1214);
        float v1216 = mad(v1207, v785, 1.0f);
        float v1217 = mad(v1212, v1205, v1094);
        float v1218 = mad(v1216, v1212, v1095);
        float _phi_1219_1220 = v1212;
        int _phi_1219_1221 = v1137;
        int _phi_1219_1222 = v1215;
        int _phi_1219_1223 = v1206;
        float _phi_1219_1224 = v1199;
        float _phi_1219_1225 = v1217;
        float _phi_1219_1226 = v1218;
        v1220 = _phi_1219_1220;
        v1221 = _phi_1219_1221;
        v1222 = _phi_1219_1222;
        v1223 = _phi_1219_1223;
        v1224 = _phi_1219_1224;
        v1225 = _phi_1219_1225;
        v1226 = _phi_1219_1226;
        _act_1219 = true;
    }
    if (_act_1219)
    {
        int v1227 = int(uint(v968) | uint(v1096));
        v1228 = asfloat(v783);
        bool v1229 = (0.0f == v1228);
        bool v1230 = (0 > v1227);
        bool v1231 = (v1099 || v971);
        bool v1232 = (v1229 || v1231);
        bool v1233 = (v1230 || v1232);
        if (v1233)
        {
            float _phi_1348_1349 = 0.0f;
            float _phi_1348_1350 = 0.0f;
            int _phi_1348_1351 = v1222;
            int _phi_1348_1352 = v1223;
            float _phi_1348_1353 = v1224;
            float _phi_1348_1354 = v1225;
            float _phi_1348_1355 = v1226;
            v1349 = _phi_1348_1349;
            v1350 = _phi_1348_1350;
            v1351 = _phi_1348_1351;
            v1352 = _phi_1348_1352;
            v1353 = _phi_1348_1353;
            v1354 = _phi_1348_1354;
            v1355 = _phi_1348_1355;
            _act_1348 = true;
        }
        else
        {
            _act_1234 = true;
        }
    }
    if (_act_1234)
    {
        int v1235 = int(uint(v32) + uint(256));
        int4 v1236 = _sload4(asint(_h_0_35.Load4(uint(v1235))));
        int v1237 = v1236.w;
        float v1238 = max(asfloat(0x3727c5acu), v472);
        float v1239 = (v1228 - v472);
        int v1240 = int(uint(v690) >> (uint(6) & 31u));
        float v1241 = (1.0f / v1238);
        v1242 = (v1240 == v558);
        float v1243 = asfloat(v1237);
        float v1244 = (v1243 + v1239);
        float v1245 = abs(v1239);
        float v1246 = (v1245 * v1241);
        bool v1247 = (v1241 == 0.0f);
        float v1248 = (v1247 ? 0.0f : v1246);
        bool v1249 = (v834 <= 0.0f);
        float v1250 = abs(v1244);
        float v1251 = (v1250 * v1241);
        float v1252 = (v1247 ? 0.0f : v1251);
        int v1253 = int(uint(v690) >> (uint(4) & 31u));
        int v1254 = int(uint(v1253) & uint(3));
        v1255 = min(v1248, v1252);
        int v1256 = int(uint(v1254) & uint(255));
        float v1257 = float(uint(v1256));
        v1258 = int(uint(15) & uint(v690));
        float v1259 = asfloat(v805);
        float v1260 = (v1255 * v1259);
        bool v1261 = (v1255 == 0.0f);
        bool v1262 = (v1259 == 0.0f);
        bool v1263 = (v1261 || v1262);
        float v1264 = (v1263 ? 0.0f : v1260);
        v1265 = saturate(v1264);
        int v1266 = asint(v1265);
        v1267 = (asfloat(0x3eaaaaabu) * v1257);
        int v1268 = (v1242 ? v1266 : 1065353216);
        if (v1249)
        {
            int _phi_1326_1327 = v1268;
            int _phi_1326_1328 = v1266;
            float _phi_1326_1329 = v1224;
            v1327 = _phi_1326_1327;
            v1328 = _phi_1326_1328;
            v1329 = _phi_1326_1329;
            _act_1326 = true;
        }
        else
        {
            _act_1269 = true;
        }
    }
    if (_act_1269)
    {
        float v1270 = mad(v669, 2.0f, -1.0f);
        float v1271 = mad(v674, 2.0f, -1.0f);
        float v1272 = abs(v1270);
        float v1273 = (1.0f - v1272);
        bool v1274 = (0.0f <= v1271);
        float v1275 = abs(v1271);
        float v1276 = (v1273 - v1275);
        float v1277 = (asfloat(0x80000000u) - v1276);
        float v1278 = max(v1277, v1277);
        float v1279 = saturate(v1278);
        float v1280 = (asfloat(0x80000000u) - v1279);
        float v1281 = (v1274 ? v1280 : v1279);
        bool v1282 = (0.0f <= v1270);
        float v1283 = (v1281 + v1271);
        float v1284 = (v1282 ? v1280 : v1279);
        float v1285 = (v1283 * v1283);
        float v1286 = (v1284 + v1270);
        float v1287 = mad(v1286, v1286, v1285);
        float v1288 = mad(v1276, v1276, v1287);
        float v1289 = rsqrt(v1288);
        float v1290 = (v1283 * v1289);
        bool v1291 = (v1283 == 0.0f);
        bool v1292 = (v1289 == 0.0f);
        bool v1293 = (v1291 || v1292);
        float v1294 = (v1293 ? 0.0f : v1290);
        float v1295 = (v1286 * v1289);
        bool v1296 = (v1286 == 0.0f);
        bool v1297 = (v1296 || v1292);
        float v1298 = (v1297 ? 0.0f : v1295);
        float v1299 = (v1289 * v1276);
        bool v1300 = (v1276 == 0.0f);
        bool v1301 = (v1292 || v1300);
        float v1302 = (v1301 ? 0.0f : v1299);
        int v1303 = int(uint(-1) + uint(v558));
        float v1304 = (v1294 * v537);
        bool v1305 = (v1294 == 0.0f);
        bool v1306 = (v537 == 0.0f);
        bool v1307 = (v1305 || v1306);
        float v1308 = (v1307 ? 0.0f : v1304);
        float v1309 = mad(v1298, v542, v1308);
        float v1310 = mad(v1302, v532, v1309);
        bool v1311 = (uint(2) > uint(v1303));
        float v1312 = (asfloat(0x3c23d70au) - v837);
        float v1313 = (v1311 ? v1312 : 1.0f);
        float v1314 = (v1313 + v1310);
        float v1315 = (v1311 ? v1314 : 1.0f);
        float v1316 = (asfloat(0x42c80000u) * v1315);
        float v1317 = saturate(v1316);
        float v1318 = (v1311 ? v1317 : 1.0f);
        float v1319 = max(v1224, v1318);
        float v1320 = (v1311 ? v1319 : 1.0f);
        bool v1321 = (asfloat(0x3f400000u) > v1310);
        float v1322 = (v1242 ? v1265 : 1.0f);
        float v1323 = (v1321 ? 1.0f : 0.0f);
        float v1324 = max(v1322, v1323);
        int v1325 = asint(v1324);
        int _phi_1326_1327 = v1325;
        int _phi_1326_1328 = v1303;
        float _phi_1326_1329 = v1320;
        v1327 = _phi_1326_1327;
        v1328 = _phi_1326_1328;
        v1329 = _phi_1326_1329;
        _act_1326 = true;
    }
    if (_act_1326)
    {
        float v1330 = (asfloat(0x42800000u) * v1255);
        float v1331 = saturate(v1330);
        float v1332 = asfloat(v1327);
        float v1333 = (1.0f - v1332);
        int v1334 = int(uint(v1258) & uint(255));
        float v1335 = float(uint(v1334));
        float v1336 = (-0.5f * v1331);
        float v1337 = (v840 * v1333);
        bool v1338 = (v840 == 0.0f);
        bool v1339 = (v1333 == 0.0f);
        bool v1340 = (v1338 || v1339);
        float v1341 = (v1340 ? 0.0f : v1337);
        float v1342 = asfloat(v1222);
        float v1343 = mad(v840, v1333, v1342);
        int v1344 = asint(v1343);
        float v1345 = mad(v1336, v785, 1.0f);
        float v1346 = mad(v1341, v1335, v1225);
        float v1347 = mad(v1345, v1341, v1226);
        float _phi_1348_1349 = v1341;
        float _phi_1348_1350 = v1267;
        int _phi_1348_1351 = v1344;
        int _phi_1348_1352 = v1328;
        float _phi_1348_1353 = v1329;
        float _phi_1348_1354 = v1346;
        float _phi_1348_1355 = v1347;
        v1349 = _phi_1348_1349;
        v1350 = _phi_1348_1350;
        v1351 = _phi_1348_1351;
        v1352 = _phi_1348_1352;
        v1353 = _phi_1348_1353;
        v1354 = _phi_1348_1354;
        v1355 = _phi_1348_1355;
        _act_1348 = true;
    }
    if (_act_1348)
    {
        float v1356 = asfloat(v1351);
        v1357 = (0.0f < v1356);
        float v1358 = (1.0f / v1356);
        int v1359 = asint(v1358);
        int v1360 = int(uint(v1351) & uint(8388607));
        int v1361 = int(uint(v1360) | uint(8388608));
        int v1362 = int(uint(v1351) >> (uint(23) & 31u));
        int v1363 = int(uint(v1362) & uint(255));
        int v1364 = int(uint(v1363) - uint(1));
        bool v1365 = (uint(v1364) <= uint(250));
        int v1366 = int(uint(v1359) & uint(8388607));
        int v1367 = int(uint(v1366) | uint(8388608));
        int v1368 = int(uint(v1361) * uint(v1367));
        int v1369 = int(uint(v1359) & uint(2147483647));
        float v1370 = asfloat(v1369);
        int v1371 = int(uint(v1351) & uint(2139095040));
        float v1372 = asfloat(v1371);
        float v1373 = (v1370 * v1372);
        float v1374 = (v1373 * asfloat(0x34000000u));
        float v1375 = float(v1368);
        float v1376 = (v1375 * v1374);
        float v1377 = round(v1376);
        int v1378 = int(v1377);
        int v1379 = int(uint(v1359) - uint(v1378));
        int v1380 = int(uint(v1379) & uint(8388607));
        int v1381 = int(uint(v1380) | uint(8388608));
        int v1382 = int(uint(v1361) * uint(v1381));
        int v1383 = int(uint(v1382) << (uint(1) & 31u));
        int v1384 = int(uint(0) - uint(v1361));
        bool v1385 = (v1383 > v1361);
        int v1386 = (v1385 ? 1 : 0);
        int v1387 = int(uint(v1379) - uint(v1386));
        bool v1388 = (v1383 < v1384);
        int v1389 = (v1388 ? 1 : 0);
        int v1390 = int(uint(v1387) + uint(v1389));
        int v1391 = (v1365 ? v1390 : v1359);
        float v1392 = asfloat(v1391);
        float v1393 = asfloat(v1352);
        float v1394 = (v1357 ? v1392 : v1393);
        float v1395 = mad(v1354, v1394, 0.5f);
        float v1396 = (v1357 ? v1395 : asfloat(0x00000001u));
        int v1397 = asint(v1396);
        float v1398 = (v1355 * v1394);
        bool v1399 = (v1355 == 0.0f);
        bool v1400 = (v1394 == 0.0f);
        bool v1401 = (v1399 || v1400);
        float v1402 = (v1401 ? 0.0f : v1398);
        float v1403 = (v1357 ? v1402 : 1.0f);
        float v1404 = asfloat(v963);
        float v1405 = (v1404 * v1394);
        bool v1406 = (v1404 == 0.0f);
        bool v1407 = (v1406 || v1400);
        float v1408 = (v1407 ? 0.0f : v1405);
        v1409 = (v1357 ? v1408 : v1404);
        v1410 = asint(v1409);
        float v1411 = (v1090 * v1394);
        bool v1412 = (v1090 == 0.0f);
        bool v1413 = (v1412 || v1400);
        float v1414 = (v1413 ? 0.0f : v1411);
        v1415 = (v1357 ? v1414 : v1090);
        v1416 = asint(v1415);
        float v1417 = (v1220 * v1394);
        bool v1418 = (v1220 == 0.0f);
        bool v1419 = (v1418 || v1400);
        float v1420 = (v1419 ? 0.0f : v1417);
        v1421 = (v1357 ? v1420 : v1220);
        int v1422 = int(v1396);
        int v1423 = (v1357 ? v1422 : v1397);
        float v1424 = (v1349 * v1394);
        bool v1425 = (v1349 == 0.0f);
        bool v1426 = (v1425 || v1400);
        float v1427 = (v1426 ? 0.0f : v1424);
        v1428 = (v1357 ? v1427 : v1349);
        float v1429 = (v1403 * v1353);
        bool v1430 = (v1403 == 0.0f);
        bool v1431 = (v1353 == 0.0f);
        bool v1432 = (v1430 || v1431);
        float v1433 = (v1432 ? 0.0f : v1429);
        v1434 = (v1357 ? v1433 : 1.0f);
        int v1435 = int(uint(1) + uint(v1423));
        v1436 = (v1357 ? v1435 : v1397);
        float v1437 = max(asfloat(0x3a83126fu), v472);
        bool v1438 = (0.0f < v1415);
        bool v1439 = (0.0f < v1409);
        bool v1440 = (0.0f < v1428);
        bool v1441 = (0.0f < v1421);
        float v1442 = (1.0f / v1437);
        int v1443 = int(uint(v50) + uint(1216));
        int v1444 = int(uint(v1443) >> (uint(5) & 31u));
        int v1445 = int(uint(v1444) << (uint(2) & 31u));
        int4 v1446 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v1445)))), 0, 0, 0);
        int v1447 = v1446.x;
        bool v1448 = (v1447 < 0);
        int v1449 = int(uint(v1447) & uint(268435455));
        int v1450 = (v1448 ? int(HEAP_VIEW_SLOT) : v1449);
        int v1451 = int(uint(v1447) << (uint(4) & 31u));
        int v1452 = int(min(uint(v1450), NULL_SLOT));
        int v1455 = int(uint(v1447) >> (uint(26) & 31u));
        int v1456 = int(uint(v1455) & uint(12));
        int v1457 = (v1448 ? v1451 : v1456);
        ByteAddressBuffer _h_32_1454 = ResourceDescriptorHeap[uint(v1452)];
        int4 v1458 = int4(WaveReadLaneFirst(asint(_h_32_1454.Load(uint(v1457)))), 0, 0, 0);
        int v1459 = v1458.x;
        int v1460 = int(uint(v14) + uint(288));
        int v1461 = int(uint(v1460) >> (uint(5) & 31u));
        int v1462 = int(uint(v1461) << (uint(2) & 31u));
        int4 v1463 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v1462)))), 0, 0, 0);
        int v1464 = v1463.x;
        int v1465 = int(uint(v1464) & uint(-805306369));
        int v1466 = int(min(uint(v1465), NULL_SLOT));
        Texture2D<float4> _h_32_1468 = ResourceDescriptorHeap[uint(v1466)];
        float4 v1471 = _h_32_1468.GatherRed(_s1, float2(v612, v619));
        float v1472 = v1471.x;
        float v1473 = v1471.y;
        float v1474 = v1471.z;
        float v1475 = v1471.w;
        float4 v1476 = _h_32_1468.GatherGreen(_s1, float2(v612, v619));
        float v1477 = v1476.x;
        float v1478 = v1476.y;
        float v1479 = v1476.z;
        float v1480 = v1476.w;
        float4 v1481 = _h_32_1468.GatherBlue(_s1, float2(v612, v619));
        float v1482 = v1481.x;
        float v1483 = v1481.y;
        float v1484 = v1481.z;
        float v1485 = v1481.w;
        int v1486 = int(uint(v14) + uint(224));
        int v1487 = int(uint(v1486) >> (uint(5) & 31u));
        int v1488 = int(uint(v1487) << (uint(2) & 31u));
        int4 v1489 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v1488)))), 0, 0, 0);
        int v1490 = v1489.x;
        int v1491 = int(uint(v1490) & uint(-805306369));
        v1492 = int(min(uint(v1491), NULL_SLOT));
        Texture2D<float4> _h_32_1494 = ResourceDescriptorHeap[uint(v1492)];
        float4 v1495 = _h_32_1494.GatherGreen(_s1, float2(v180, v186));
        float v1496 = v1495.x;
        float v1497 = v1495.y;
        float v1498 = v1495.z;
        float v1499 = v1495.w;
        int v1500 = int(uint(v32) + uint(512));
        int4 v1501 = _sload4(asint(_h_0_35.Load4(uint(v1500))));
        int v1502 = v1501.x;
        int v1503 = v1501.y;
        v1504 = v1501.z;
        float v1505 = asfloat(v1502);
        float v1506 = mad(v1505, v180, -0.5f);
        float v1507 = asfloat(v1503);
        float v1508 = mad(v1507, v186, -0.5f);
        float v1509 = frac(v1506);
        float v1510 = frac(v1508);
        float v1511 = (1.0f - v1509);
        float v1512 = (1.0f - v1510);
        float v1513 = (v1496 - v472);
        float v1514 = (v1497 - v472);
        float v1515 = (v1438 ? v1474 : 0.0f);
        float v1516 = (v1515 * v1415);
        bool v1517 = (v1515 == 0.0f);
        v1518 = (v1415 == 0.0f);
        bool v1519 = (v1517 || v1518);
        float v1520 = (v1519 ? 0.0f : v1516);
        float v1521 = (v1438 ? v1479 : 0.0f);
        float v1522 = (v1521 * v1415);
        bool v1523 = (v1521 == 0.0f);
        bool v1524 = (v1523 || v1518);
        float v1525 = (v1524 ? 0.0f : v1522);
        float v1526 = abs(v1513);
        float v1527 = (v1526 * v1442);
        bool v1528 = (v1442 == 0.0f);
        float v1529 = (v1528 ? 0.0f : v1527);
        float v1530 = (v1498 - v472);
        float v1531 = abs(v1514);
        float v1532 = (v1531 * v1442);
        float v1533 = (v1528 ? 0.0f : v1532);
        float v1534 = (v1499 - v472);
        bool v1535 = (asfloat(0x3d4ccccdu) > v1529);
        float v1536 = (v1439 ? v1475 : 0.0f);
        float v1537 = mad(v1536, v1409, v1520);
        float v1538 = abs(v1530);
        float v1539 = (v1538 * v1442);
        float v1540 = (v1528 ? 0.0f : v1539);
        float v1541 = abs(v1534);
        float v1542 = (v1541 * v1442);
        float v1543 = (v1528 ? 0.0f : v1542);
        bool v1544 = (asfloat(0x3d4ccccdu) > v1533);
        float v1545 = (v1439 ? v1480 : 0.0f);
        float v1546 = mad(v1545, v1409, v1525);
        float v1547 = (v1438 ? v1484 : 0.0f);
        float v1548 = (v1547 * v1415);
        bool v1549 = (v1547 == 0.0f);
        bool v1550 = (v1549 || v1518);
        float v1551 = (v1550 ? 0.0f : v1548);
        bool v1552 = (asfloat(0x3d4ccccdu) > v1540);
        float v1553 = (v1439 ? v1485 : 0.0f);
        float v1554 = mad(v1553, v1409, v1551);
        float v1555 = (v1440 ? v1473 : 0.0f);
        float v1556 = mad(v1555, v1428, v1537);
        float v1557 = (v1535 ? 1.0f : 0.0f);
        float v1558 = (v1510 * v1557);
        bool v1559 = (v1510 == 0.0f);
        bool v1560 = (v1557 == 0.0f);
        bool v1561 = (v1559 || v1560);
        float v1562 = (v1561 ? 0.0f : v1558);
        float v1563 = (v1544 ? 1.0f : 0.0f);
        float v1564 = (v1509 * v1563);
        bool v1565 = (v1509 == 0.0f);
        bool v1566 = (v1563 == 0.0f);
        bool v1567 = (v1565 || v1566);
        float v1568 = (v1567 ? 0.0f : v1564);
        bool v1569 = (asfloat(0x3d4ccccdu) > v1543);
        float v1570 = (v1440 ? v1478 : 0.0f);
        float v1571 = mad(v1570, v1428, v1546);
        float v1572 = (v1552 ? 1.0f : 0.0f);
        float v1573 = (v1509 * v1572);
        bool v1574 = (v1572 == 0.0f);
        bool v1575 = (v1565 || v1574);
        float v1576 = (v1575 ? 0.0f : v1573);
        float v1577 = (v1568 * v1510);
        bool v1578 = (v1568 == 0.0f);
        bool v1579 = (v1578 || v1559);
        v1580 = (v1579 ? 0.0f : v1577);
        float v1581 = (v1441 ? v1477 : 0.0f);
        float v1582 = mad(v1581, v1421, v1571);
        float v1583 = (v1562 * v1511);
        bool v1584 = (v1562 == 0.0f);
        bool v1585 = (v1511 == 0.0f);
        bool v1586 = (v1584 || v1585);
        v1587 = (v1586 ? 0.0f : v1583);
        float v1588 = (v1569 ? 1.0f : 0.0f);
        float v1589 = (v1511 * v1588);
        bool v1590 = (v1588 == 0.0f);
        bool v1591 = (v1585 || v1590);
        float v1592 = (v1591 ? 0.0f : v1589);
        float v1593 = (v1440 ? v1483 : 0.0f);
        float v1594 = mad(v1593, v1428, v1554);
        float v1595 = (v1576 * v1512);
        bool v1596 = (v1576 == 0.0f);
        bool v1597 = (v1512 == 0.0f);
        bool v1598 = (v1596 || v1597);
        v1599 = (v1598 ? 0.0f : v1595);
        bool v1600 = (0.0f < v1587);
        float v1601 = (v1592 * v1512);
        bool v1602 = (v1592 == 0.0f);
        bool v1603 = (v1602 || v1597);
        v1604 = (v1603 ? 0.0f : v1601);
        bool v1605 = (0.0f < v1580);
        float v1606 = (v1441 ? v1472 : 0.0f);
        float v1607 = mad(v1606, v1421, v1556);
        float v1608 = (v1441 ? v1482 : 0.0f);
        float v1609 = mad(v1608, v1421, v1594);
        bool v1610 = (0.0f < v1599);
        bool v1611 = (0.0f < v1604);
        float v1612 = asfloat(v1459);
        float v1613 = (v1612 * v1607);
        bool v1614 = (v1612 == 0.0f);
        bool v1615 = (v1607 == 0.0f);
        bool v1616 = (v1614 || v1615);
        v1617 = (v1616 ? 0.0f : v1613);
        float v1618 = (v1612 * v1582);
        bool v1619 = (v1582 == 0.0f);
        bool v1620 = (v1614 || v1619);
        v1621 = (v1620 ? 0.0f : v1618);
        float v1622 = (v1612 * v1609);
        bool v1623 = (v1609 == 0.0f);
        bool v1624 = (v1614 || v1623);
        v1625 = (v1624 ? 0.0f : v1622);
        bool v1626 = (!v1600);
        bool v1627 = (!v1605);
        bool v1628 = (v1627 && v1626);
        bool v1629 = (!v1610);
        bool v1630 = (v1629 && v1628);
        bool v1631 = (!v1611);
        bool v1632 = (v1631 && v1630);
        if (v1632)
        {
            float _phi_1656_1657 = 1.0f;
            v1657 = _phi_1656_1657;
            _act_1656 = true;
        }
        else
        {
            _act_1633 = true;
        }
    }
    if (_act_1633)
    {
        Texture2D<float4> _h_33_1494 = ResourceDescriptorHeap[uint(v1492)];
        float4 v1634 = _h_33_1494.GatherRed(_s1, float2(v180, v186));
        float v1635 = v1634.x;
        float v1636 = v1634.y;
        float v1637 = v1634.z;
        float v1638 = v1634.w;
        float v1639 = (v1587 + v1580);
        float v1640 = (v1599 + v1604);
        float v1641 = (v1639 + v1640);
        float v1642 = (1.0f / v1641);
        float v1643 = (v1636 * v1580);
        bool v1644 = (v1636 == 0.0f);
        bool v1645 = (v1580 == 0.0f);
        bool v1646 = (v1644 || v1645);
        float v1647 = (v1646 ? 0.0f : v1643);
        float v1648 = mad(v1635, v1587, v1647);
        float v1649 = mad(v1638, v1604, v1648);
        float v1650 = mad(v1637, v1599, v1649);
        float v1651 = (v1650 * v1642);
        bool v1652 = (v1650 == 0.0f);
        bool v1653 = (v1642 == 0.0f);
        bool v1654 = (v1652 || v1653);
        float v1655 = (v1654 ? 0.0f : v1651);
        float _phi_1656_1657 = v1655;
        v1657 = _phi_1656_1657;
        _act_1656 = true;
    }
    if (_act_1656)
    {
        int v1658 = int(uint(v32) + uint(176));
        int4 v1659 = _sload4(asint(_h_0_35.Load4(uint(v1658))));
        int v1660 = v1659.z;
        int v1661 = v1659.w;
        float v1662 = (v1091 * v1415);
        bool v1663 = (v1091 == 0.0f);
        bool v1664 = (v1663 || v1518);
        float v1665 = (v1664 ? 0.0f : v1662);
        int v1666 = int(uint(23) & uint(v299));
        int v1667 = int(uint(v32) + uint(208));
        int4 v1668 = _sload4(asint(_h_0_35.Load4(uint(v1667))));
        int v1669 = v1668.w;
        float v1670 = (v1357 ? 0.0f : 1.0f);
        v1671 = (0.5f > v1670);
        float v1672 = max(v1657, v1657);
        float v1673 = saturate(v1672);
        float v1674 = mad(v964, v1409, v1665);
        bool v1675 = (3 != v1666);
        float v1676 = (-1.0f + v424);
        float v1677 = (v1673 * v1673);
        float v1678 = mad(v1350, v1428, v1674);
        float v1679 = asfloat(v1504);
        float v1680 = mad(v1679, v1676, 1.0f);
        float v1681 = (v1677 * v1677);
        float v1682 = asfloat(v1221);
        float v1683 = mad(v1682, v1421, v1678);
        float v1684 = asfloat(v1660);
        float v1685 = asfloat(v1661);
        float v1686 = (v1684 - v1685);
        float v1687 = (v424 - v1683);
        float v1688 = (v1681 * v1434);
        bool v1689 = (v1681 == 0.0f);
        float v1690 = (v1689 ? 0.0f : v1688);
        float v1691 = asfloat(v1669);
        bool v1692 = (v1691 > 0.0f);
        float v1693 = (1.0f / v1686);
        int v1694 = asint(v1693);
        float v1695 = abs(v1687);
        float v1696 = (v1695 - v1685);
        float v1697 = asfloat(v523);
        bool v1698 = (0.0f < v1697);
        int v1699 = WaveReadLaneFirst(v1694);
        int v1700 = int(uint(v1699) & uint(2147483647));
        int v1701 = int(uint(v1699) >> (uint(23) & 31u));
        int v1702 = int(uint(v1701) & uint(255));
        int v1703 = int(uint(v1699) & uint(8388607));
        int v1704 = int(uint(v1699) >> (uint(31) & 31u));
        bool v1705 = (v1702 == 0);
        bool v1706 = (v1702 == 255);
        bool v1707 = (v1703 == 0);
        int v1708 = int(uint(v1699) & uint(4194304));
        bool v1709 = (v1708 != 0);
        int v1710 = (v1707 ? 6 : 7);
        int v1711 = (v1705 ? v1710 : 8);
        int v1712 = (v1706 ? 9 : v1711);
        int v1713 = int(uint(11) - uint(v1712));
        bool v1714 = (v1704 != 0);
        int v1715 = (v1714 ? v1713 : v1712);
        int v1716 = (v1709 ? 1 : 0);
        bool v1717 = (!v1707);
        bool v1718 = (v1717 && v1706);
        int v1719 = (v1718 ? v1716 : v1715);
        int v1720 = int(uint(516) >> (uint(v1719) & 31u));
        int v1721 = int(uint(v1720) & uint(1));
        bool v1722 = (v1721 != 0);
        int v1723 = (v1722 ? v1700 : v1699);
        bool v1724 = (5 != v422);
        float v1725 = asfloat(v1723);
        float v1726 = (v1725 * v1696);
        bool v1727 = (v1725 == 0.0f);
        bool v1728 = (v1696 == 0.0f);
        bool v1729 = (v1727 || v1728);
        float v1730 = (v1729 ? 0.0f : v1726);
        float v1731 = saturate(v1730);
        v1732 = (2 == v422);
        float v1733 = (v1690 * v1731);
        bool v1734 = (v1731 == 0.0f);
        float v1735 = (v1734 ? 0.0f : v1733);
        float v1736 = (v1735 * v1680);
        bool v1737 = (v1735 == 0.0f);
        bool v1738 = (v1680 == 0.0f);
        bool v1739 = (v1737 || v1738);
        v1740 = (v1739 ? 0.0f : v1736);
        bool v1741 = (v1675 && v1671);
        bool v1742 = (v1692 && v1741);
        bool v1743 = (v1698 && v1742);
        v1744 = (v1724 && v1743);
        bool v1745 = (!v520);
        bool v1746 = (!v1732);
        bool v1747 = (v1746 && v1745);
        if (v1747)
        {
            int _phi_1762_1763 = v526;
            v1763 = _phi_1762_1763;
            _act_1762 = true;
        }
        else
        {
            _act_1748 = true;
        }
    }
    if (_act_1748)
    {
        int v1749 = int(uint(v32) + uint(400));
        int4 v1750 = _sload4(asint(_h_0_35.Load4(uint(v1749))));
        int v1751 = v1750.x;
        int v1752 = v1750.y;
        float v1753 = (1.0f - v525);
        float v1754 = asfloat(v1752);
        float v1755 = mad(v1754, v1753, v525);
        int v1756 = asint(v1755);
        float v1757 = asfloat(v1751);
        bool v1758 = (v1757 > 0.0f);
        bool v1759 = (v1732 || v520);
        bool v1760 = (v1758 && v1759);
        int v1761 = (v1760 ? v1756 : v526);
        int _phi_1762_1763 = v1761;
        v1763 = _phi_1762_1763;
        _act_1762 = true;
    }
    if (_act_1762)
    {
        int v1764 = int(uint(v32) + uint(480));
        int4 v1765 = _sload4(asint(_h_0_35.Load4(uint(v1764))));
        int v1766 = v1765.z;
        float v1767 = asfloat(v1766);
        float v1768 = asfloat(v1763);
        float v1769 = (v1767 * v1768);
        bool v1770 = (v1767 == 0.0f);
        bool v1771 = (v1768 == 0.0f);
        bool v1772 = (v1770 || v1771);
        float v1773 = (v1772 ? 0.0f : v1769);
        int v1774 = asint(v1773);
        float v1775 = (v1744 ? v1740 : v1434);
        float v1776 = (asfloat(0x41800000u) * v1775);
        float v1777 = (v1671 ? v1776 : v1775);
        float v1778 = (v1777 * v1768);
        bool v1779 = (v1777 == 0.0f);
        bool v1780 = (v1779 || v1771);
        float v1781 = (v1780 ? 0.0f : v1778);
        float v1782 = (v1671 ? v1781 : v1775);
        float v1783 = (v1767 * v1782);
        bool v1784 = (v1782 == 0.0f);
        bool v1785 = (v1770 || v1784);
        float v1786 = (v1785 ? 0.0f : v1783);
        float v1787 = (v1671 ? v1786 : v1775);
        float v1788 = max(1.0f, v1787);
        float v1789 = (v1671 ? v1788 : v1775);
        int v1790 = asint(v1789);
        int v1791 = int(v1789);
        int v1792 = (v1671 ? v1791 : v1790);
        bool v1793 = (v1792 < v1436);
        int v1794 = (v1793 ? v1792 : v1436);
        int v1795 = (v1671 ? v1794 : 1);
        float v1796 = sqrt(v1617);
        bool v1797 = (v1732 || v520);
        int v1798 = (v1797 ? v809 : v808);
        bool v1799 = (1.0f < v1617);
        float v1800 = sqrt(v1621);
        bool v1801 = (v1798 < v1795);
        int v1802 = (v1801 ? v1798 : v1795);
        bool v1803 = (1.0f < v1621);
        float v1804 = sqrt(v1625);
        float v1805 = float(v1802);
        bool v1806 = (1.0f < v1625);
        float v1807 = sqrt(v410);
        int v1808 = asint(v1807);
        float v1809 = (1.0f / v1805);
        bool v1810 = (1.0f < v410);
        float v1811 = sqrt(v403);
        int v1812 = asint(v1811);
        bool v1813 = (1.0f < v403);
        float v1814 = sqrt(v513);
        float v1815 = (1.0f - v1809);
        float v1816 = (v1799 ? v1796 : v1617);
        float v1817 = (v1810 ? v1807 : v410);
        float v1818 = (v1816 - v1817);
        bool v1819 = (1.0f < v513);
        float v1820 = mad(v1818, v1815, v1817);
        int v1821 = asint(v1820);
        float v1822 = (v1803 ? v1800 : v1621);
        float v1823 = (v1813 ? v1811 : v403);
        float v1824 = (v1822 - v1823);
        bool v1825 = (1.0f < v1820);
        float v1826 = mad(v1824, v1815, v1823);
        int v1827 = asint(v1826);
        float v1828 = (v1806 ? v1804 : v1625);
        float v1829 = (v1819 ? v1814 : v513);
        float v1830 = (v1828 - v1829);
        int v1831 = asint(v1830);
        float v1832 = (v1820 * v1820);
        int v1833 = asint(v1832);
        float v1834 = (v1826 * v1826);
        int v1835 = asint(v1834);
        float v1836 = mad(v1830, v1815, v1829);
        int v1837 = asint(v1836);
        int v1838 = (v1825 ? v1833 : v1821);
        bool v1839 = (1.0f < v1826);
        float v1840 = (0.0f - v792);
        int v1841 = asint(v1840);
        float v1842 = (v1836 * v1836);
        int v1843 = asint(v1842);
        int v1844 = (v1839 ? v1835 : v1827);
        bool v1845 = (1.0f < v1836);
        int v1846 = (v1845 ? v1843 : v1837);
        int _phi_1847_1848 = v1410;
        int _phi_1847_1849 = v1846;
        int _phi_1847_1850 = v1844;
        int _phi_1847_1851 = v1838;
        int _phi_1847_1852 = v1416;
        float _phi_1847_1853 = v1832;
        float _phi_1847_1854 = v1834;
        int _phi_1847_1855 = v1843;
        int _phi_1847_1856 = v1831;
        int _phi_1847_1857 = v1808;
        float _phi_1847_1858 = v1421;
        int _phi_1847_1859 = v1812;
        float _phi_1847_1860 = v1814;
        float _phi_1847_1861 = v1428;
        float _phi_1847_1862 = v1815;
        int _phi_1847_1863 = v1774;
        int _phi_1847_1864 = v1795;
        int _phi_1847_1865 = v1436;
        int _phi_1847_1866 = v1221;
        int _phi_1847_1867 = v1841;
        float _phi_1847_1868 = v1625;
        v1848 = _phi_1847_1848;
        v1849 = _phi_1847_1849;
        v1850 = _phi_1847_1850;
        v1851 = _phi_1847_1851;
        v1852 = _phi_1847_1852;
        v1853 = _phi_1847_1853;
        v1854 = _phi_1847_1854;
        v1855 = _phi_1847_1855;
        v1856 = _phi_1847_1856;
        v1857 = _phi_1847_1857;
        v1858 = _phi_1847_1858;
        v1859 = _phi_1847_1859;
        v1860 = _phi_1847_1860;
        v1861 = _phi_1847_1861;
        v1862 = _phi_1847_1862;
        v1863 = _phi_1847_1863;
        v1864 = _phi_1847_1864;
        v1865 = _phi_1847_1865;
        v1866 = _phi_1847_1866;
        v1867 = _phi_1847_1867;
        v1868 = _phi_1847_1868;
        _act_1847 = true;
    }
    if (_act_1847)
    {
        int _phi_1872_1873 = v1848;
        int _phi_1872_1874 = v1849;
        int _phi_1872_1875 = v1850;
        int _phi_1872_1876 = v1851;
        int _phi_1872_1877 = v1852;
        float _phi_1872_1878 = v1853;
        float _phi_1872_1879 = v1854;
        int _phi_1872_1880 = v1855;
        int _phi_1872_1881 = v1856;
        int _phi_1872_1882 = v1857;
        float _phi_1872_1883 = v1858;
        int _phi_1872_1884 = v1859;
        float _phi_1872_1885 = v1860;
        float _phi_1872_1886 = v1861;
        float _phi_1872_1887 = v1862;
        int _phi_1872_1888 = v1863;
        int _phi_1872_1889 = v1864;
        int _phi_1872_1890 = v1865;
        int _phi_1872_1891 = v1866;
        int _phi_1872_1892 = v1867;
        float _phi_1872_1893 = v1868;
        v1873 = _phi_1872_1873;
        v1874 = _phi_1872_1874;
        v1875 = _phi_1872_1875;
        v1876 = _phi_1872_1876;
        v1877 = _phi_1872_1877;
        v1878 = _phi_1872_1878;
        v1879 = _phi_1872_1879;
        v1880 = _phi_1872_1880;
        v1881 = _phi_1872_1881;
        v1882 = _phi_1872_1882;
        v1883 = _phi_1872_1883;
        v1884 = _phi_1872_1884;
        v1885 = _phi_1872_1885;
        v1886 = _phi_1872_1886;
        v1887 = _phi_1872_1887;
        v1888 = _phi_1872_1888;
        v1889 = _phi_1872_1889;
        v1890 = _phi_1872_1890;
        v1891 = _phi_1872_1891;
        v1892 = _phi_1872_1892;
        v1893 = _phi_1872_1893;
        _act_1872 = true;
    }
    if (_act_1869)
    {
        int v1870 = (v238 ? 0 : v457);
        int v1871 = (v238 ? 0 : v607);
        int _phi_1872_1873 = v1871;
        int _phi_1872_1874 = v514;
        int _phi_1872_1875 = v404;
        int _phi_1872_1876 = v411;
        int _phi_1872_1877 = v1870;
        float _phi_1872_1878 = v180;
        float _phi_1872_1879 = v186;
        int _phi_1872_1880 = v299;
        int _phi_1872_1881 = v526;
        int _phi_1872_1882 = v422;
        float _phi_1872_1883 = 0.0f;
        int _phi_1872_1884 = v523;
        float _phi_1872_1885 = v424;
        float _phi_1872_1886 = 0.0f;
        float _phi_1872_1887 = 0.0f;
        int _phi_1872_1888 = v567;
        int _phi_1872_1889 = v570;
        int _phi_1872_1890 = 0;
        int _phi_1872_1891 = 0;
        int _phi_1872_1892 = v569;
        float _phi_1872_1893 = 0.0f;
        v1873 = _phi_1872_1873;
        v1874 = _phi_1872_1874;
        v1875 = _phi_1872_1875;
        v1876 = _phi_1872_1876;
        v1877 = _phi_1872_1877;
        v1878 = _phi_1872_1878;
        v1879 = _phi_1872_1879;
        v1880 = _phi_1872_1880;
        v1881 = _phi_1872_1881;
        v1882 = _phi_1872_1882;
        v1883 = _phi_1872_1883;
        v1884 = _phi_1872_1884;
        v1885 = _phi_1872_1885;
        v1886 = _phi_1872_1886;
        v1887 = _phi_1872_1887;
        v1888 = _phi_1872_1888;
        v1889 = _phi_1872_1889;
        v1890 = _phi_1872_1890;
        v1891 = _phi_1872_1891;
        v1892 = _phi_1872_1892;
        v1893 = _phi_1872_1893;
        _act_1872 = true;
    }
    if (_act_1872)
    {
        v1894 = asfloat(v287);
        float v1895 = asfloat(v1874);
        float v1896 = (v1894 * v1895);
        v1897 = (v1894 == 0.0f);
        bool v1898 = (v1895 == 0.0f);
        bool v1899 = (v1897 || v1898);
        float v1900 = (v1899 ? 0.0f : v1896);
        float v1901 = asfloat(v1880);
        v1902 = (v238 ? v1900 : v1901);
        v1903 = asint(v1902);
        float v1904 = asfloat(v1875);
        float v1905 = (v1894 * v1904);
        bool v1906 = (v1904 == 0.0f);
        bool v1907 = (v1897 || v1906);
        float v1908 = (v1907 ? 0.0f : v1905);
        v1909 = (v238 ? v1908 : v1879);
        v1910 = asint(v1909);
        v1911 = asfloat(v1876);
        float v1912 = (v1894 * v1911);
        bool v1913 = (v1911 == 0.0f);
        bool v1914 = (v1897 || v1913);
        float v1915 = (v1914 ? 0.0f : v1912);
        v1916 = (v238 ? v1915 : v1878);
        v1917 = asint(v1916);
        bool v1918 = (v566 == 0);
        int v1919 = int(uint(v14) + uint(256));
        int v1920 = int(uint(v1919) >> (uint(5) & 31u));
        int v1921 = int(uint(v1920) << (uint(2) & 31u));
        int4 v1922 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v1921)))), 0, 0, 0);
        int v1923 = v1922.x;
        int v1924 = int(uint(v1923) & uint(-805306369));
        int v1925 = int(min(uint(v1924), NULL_SLOT));
        Texture2D<uint4> _h_39_1927 = ResourceDescriptorHeap[uint(v1925)];
        int4 v1928 = int4(_h_39_1927.Load(int3(v16, v18, 0)));
        int v1929 = v1928.y;
        v1930 = (v238 ? v1929 : v1874);
        int v1931 = int(uint(v1930) >> (uint(2) & 31u));
        int v1932 = (v238 ? v1931 : v1875);
        int v1933 = int(uint(1) & uint(v1932));
        v1934 = (v238 ? v1933 : v1875);
        v1935 = (1 == v1934);
        if (v1918)
        {
            _act_2006 = true;
        }
        else
        {
            _act_1936 = true;
        }
    }
    if (_act_1936)
    {
        float v1937 = min(v1916, 0.0f);
        float v1938 = max(v1916, 0.0f);
        float v1939 = min(v1938, asfloat(0x477f8000u));
        float v1940 = max(v1937, v1939);
        float v1941 = min(v1937, asfloat(0x477f8000u));
        int v1942 = int(uint(v1917) & uint(2147483647));
        bool v1943 = (uint(v1942) > uint(2139095040));
        float v1944 = (v1943 ? v1941 : v1940);
        float v1945 = asfloat(v1934);
        float v1946 = (v238 ? v1944 : v1945);
        float v1947 = min(v1909, 0.0f);
        float v1948 = max(v1909, 0.0f);
        float v1949 = min(v1948, asfloat(0x477f8000u));
        float v1950 = max(v1947, v1949);
        float v1951 = min(v1947, asfloat(0x477f8000u));
        int v1952 = int(uint(v1910) & uint(2147483647));
        bool v1953 = (uint(v1952) > uint(2139095040));
        float v1954 = (v1953 ? v1951 : v1950);
        float v1955 = (v238 ? v1954 : v1911);
        float v1956 = min(v1902, 0.0f);
        float v1957 = max(v1902, 0.0f);
        float v1958 = min(v1957, asfloat(0x477f8000u));
        float v1959 = max(v1956, v1958);
        float v1960 = min(v1956, asfloat(0x477f8000u));
        int v1961 = int(uint(v1903) & uint(2147483647));
        bool v1962 = (uint(v1961) > uint(2139095040));
        float v1963 = (v1962 ? v1960 : v1959);
        float v1964 = (v238 ? v1963 : v1878);
        float v1965 = max(asfloat(0x37800000u), v1946);
        float v1966 = max(v1965, v1955);
        float v1967 = (v238 ? v1966 : v1879);
        float v1968 = max(v1967, v1964);
        float v1969 = (v238 ? v1968 : v1879);
        int v1970 = asint(v1969);
        int v1971 = int(uint(125845504) + uint(v1970));
        int v1972 = (v238 ? v1971 : v1970);
        int v1973 = int(uint(2139095040) & uint(v1972));
        int v1974 = (v238 ? v1973 : v1881);
        float v1975 = asfloat(v1974);
        float v1976 = (v1975 + v1955);
        float v1977 = (v238 ? v1976 : v1911);
        int v1978 = asint(v1977);
        float v1979 = (v1975 + v1946);
        float v1980 = (v238 ? v1979 : v1945);
        int v1981 = asint(v1980);
        float v1982 = (v1975 + v1964);
        float v1983 = (v238 ? v1982 : v1878);
        int v1984 = asint(v1983);
        int v1985 = int(uint(v1974) << (uint(4) & 31u));
        int v1986 = int(uint(v1985) + uint(268435456));
        int v1987 = (v238 ? v1986 : v1903);
        int v1988 = int(uint(v1978) << (uint(9) & 31u));
        int v1989 = (v238 ? v1988 : v1978);
        int v1990 = int(uint(511) & uint(v1981));
        int v1991 = (v238 ? v1990 : v1981);
        int v1992 = int(uint(v1984) << (uint(18) & 31u));
        int v1993 = int(uint(v1992) | uint(v1987));
        int v1994 = (v238 ? v1993 : v1984);
        int v1995 = int(uint(v1994) | uint(v1989));
        int v1996 = int(uint(v1995) | uint(v1991));
        int v1997 = (v238 ? v1996 : v1984);
        int v1998 = (v238 ? v1996 : v1970);
        int v1999 = (v238 ? v1996 : v1903);
        int v2000 = (v238 ? v1996 : v1881);
        int v2001 = int(uint(v14) + uint(736));
        int v2002 = int(uint(v2001) >> (uint(5) & 31u));
        int v2003 = int(uint(v2002) << (uint(2) & 31u));
        int4 v2004 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2003)))), 0, 0, 0);
        int v2005 = v2004.x;
        int _phi_2013_2014 = v1991;
        int _phi_2013_2015 = v1989;
        int _phi_2013_2016 = v1997;
        int _phi_2013_2017 = v1998;
        int _phi_2013_2018 = v1999;
        int _phi_2013_2019 = v2000;
        int _phi_2013_2020 = v2005;
        v2014 = _phi_2013_2014;
        v2015 = _phi_2013_2015;
        v2016 = _phi_2013_2016;
        v2017 = _phi_2013_2017;
        v2018 = _phi_2013_2018;
        v2019 = _phi_2013_2019;
        v2020 = _phi_2013_2020;
        _act_2013 = true;
    }
    if (_act_2006)
    {
        int v2007 = (v238 ? 0 : v1881);
        int v2008 = int(uint(v14) + uint(704));
        int v2009 = int(uint(v2008) >> (uint(5) & 31u));
        int v2010 = int(uint(v2009) << (uint(2) & 31u));
        int4 v2011 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2010)))), 0, 0, 0);
        int v2012 = v2011.x;
        int _phi_2013_2014 = v1934;
        int _phi_2013_2015 = v1876;
        int _phi_2013_2016 = v1917;
        int _phi_2013_2017 = v1910;
        int _phi_2013_2018 = v1903;
        int _phi_2013_2019 = v2007;
        int _phi_2013_2020 = v2012;
        v2014 = _phi_2013_2014;
        v2015 = _phi_2013_2015;
        v2016 = _phi_2013_2016;
        v2017 = _phi_2013_2017;
        v2018 = _phi_2013_2018;
        v2019 = _phi_2013_2019;
        v2020 = _phi_2013_2020;
        _act_2013 = true;
    }
    if (_act_2013)
    {
        int v2021 = int(uint(v32) + uint(336));
        int4 v2022 = _sload4(asint(_h_0_35.Load4(uint(v2021))));
        v2023 = v2022.x;
        v2024 = v2022.y;
        v2025 = v2022.z;
        int v2026 = int(uint(v32) + uint(352));
        int4 v2027 = _sload4(asint(_h_0_35.Load4(uint(v2026))));
        v2028 = v2027.x;
        v2029 = v2027.y;
        v2030 = v2027.z;
        int v2031 = int(uint(v32) + uint(368));
        int4 v2032 = _sload4(asint(_h_0_35.Load4(uint(v2031))));
        v2033 = v2032.x;
        v2034 = v2032.y;
        v2035 = v2032.z;
        float v2036 = mad(v593, -2.0f, 1.0f);
        v2037 = asfloat(v2014);
        v2038 = (v238 ? v2036 : v2037);
        v2039 = asfloat(v2016);
        v2040 = asfloat(v2017);
        v2041 = asfloat(v2018);
        v2042 = asfloat(v2019);
        int v2043 = int(uint(v2020) & uint(-805306369));
        v2044 = int(min(uint(v2043), NULL_SLOT));
        if (v238)
        {
            _act_2047 = true;
        }
        else
        {
            _act_2048 = true;
        }
    }
    if (_act_2047)
    {
        RWTexture2D<float4> _h_43_2046 = ResourceDescriptorHeap[uint(v2044)];
        _h_43_2046[uint2(uint(v16), uint(v18))] = float4(v2039, v2040, v2041, v2042);
        _act_2048 = true;
    }
    if (_act_2048)
    {
        float v2049 = mad(v589, 2.0f, -1.0f);
        float v2050 = asfloat(v2015);
        float v2051 = (v238 ? v2049 : v2050);
        float v2052 = (v498 * v498);
        float v2053 = asfloat(v1890);
        float v2054 = (v238 ? v2052 : v2053);
        float v2055 = abs(v537);
        float v2056 = abs(v542);
        float v2057 = (v2055 + v2056);
        float v2058 = (v238 ? v2057 : v2042);
        float v2059 = (asfloat(0x3edb6db8u) * v415);
        float v2060 = (v238 ? v2059 : v414);
        int v2061 = asint(v2060);
        float v2062 = mad(v519, v519, v2054);
        float v2063 = (v238 ? v2062 : v2053);
        float v2064 = abs(v532);
        float v2065 = (v2058 + v2064);
        float v2066 = (v238 ? v2065 : v2042);
        int v2067 = int(uint(v2060));
        int v2068 = (v238 ? v2067 : v2061);
        v2069 = (v238 ? 0 : v1891);
        float v2070 = mad(v507, v507, v2063);
        float v2071 = (v238 ? v2070 : v2053);
        float v2072 = (1.0f / v2066);
        float v2073 = (v238 ? v2072 : v2042);
        int v2074 = asint(v2073);
        int v2075 = int(uint(v2068) << (uint(4) & 31u));
        int v2076 = (v238 ? v2075 : v2061);
        float v2077 = asfloat(v2029);
        float v2078 = asfloat(v2030);
        float v2079 = mad(v2077, v2038, v2078);
        float v2080 = (v238 ? v2079 : v2039);
        float v2081 = asfloat(v2024);
        float v2082 = asfloat(v2025);
        float v2083 = mad(v2081, v2038, v2082);
        float v2084 = (v238 ? v2083 : v2040);
        float v2085 = asfloat(v2034);
        float v2086 = asfloat(v2035);
        float v2087 = mad(v2085, v2038, v2086);
        float v2088 = (v238 ? v2087 : v2037);
        float v2089 = asfloat(v2028);
        float v2090 = mad(v2089, v2051, v2080);
        float v2091 = (v238 ? v2090 : v2039);
        float v2092 = asfloat(v2023);
        float v2093 = mad(v2092, v2051, v2084);
        float v2094 = (v238 ? v2093 : v2040);
        float v2095 = asfloat(v2033);
        float v2096 = mad(v2095, v2051, v2088);
        float v2097 = (v238 ? v2096 : v2037);
        float v2098 = (v537 * v2073);
        bool v2099 = (v537 == 0.0f);
        bool v2100 = (v2073 == 0.0f);
        bool v2101 = (v2099 || v2100);
        float v2102 = (v2101 ? 0.0f : v2098);
        float v2103 = asfloat(v1882);
        float v2104 = (v238 ? v2102 : v2103);
        v2105 = asfloat(v1892);
        float v2106 = (v2105 * v2091);
        bool v2107 = (v2105 == 0.0f);
        bool v2108 = (v2091 == 0.0f);
        bool v2109 = (v2107 || v2108);
        float v2110 = (v2109 ? 0.0f : v2106);
        float v2111 = (v238 ? v2110 : v2039);
        float v2112 = (v2105 * v2094);
        bool v2113 = (v2094 == 0.0f);
        bool v2114 = (v2107 || v2113);
        float v2115 = (v2114 ? 0.0f : v2112);
        float v2116 = (v238 ? v2115 : v2050);
        float v2117 = (v2105 * v2097);
        bool v2118 = (v2097 == 0.0f);
        bool v2119 = (v2107 || v2118);
        float v2120 = (v2119 ? 0.0f : v2117);
        float v2121 = (v238 ? v2120 : v1885);
        int v2122 = asint(v2121);
        float v2123 = rsqrt(v2071);
        float v2124 = (v238 ? v2123 : v2037);
        float v2125 = (v2111 * v2111);
        float v2126 = (v238 ? v2125 : v2040);
        float v2127 = (asfloat(0x80000000u) - v2073);
        float v2128 = (v532 * v2127);
        bool v2129 = (v532 == 0.0f);
        bool v2130 = (v2127 == 0.0f);
        bool v2131 = (v2129 || v2130);
        float v2132 = (v2131 ? 0.0f : v2128);
        float v2133 = saturate(v2132);
        float v2134 = (v238 ? v2133 : 0.0f);
        bool v2135 = (0.0f <= v2104);
        float v2136 = mad(v2116, v2116, v2126);
        float v2137 = (v238 ? v2136 : v2040);
        float v2138 = (v2124 * v519);
        bool v2139 = (v2124 == 0.0f);
        bool v2140 = (v519 == 0.0f);
        bool v2141 = (v2139 || v2140);
        float v2142 = (v2141 ? 0.0f : v2138);
        float v2143 = (v238 ? v2142 : 0.0f);
        float v2144 = (asfloat(0x80000000u) - v498);
        float v2145 = (v2124 * v2144);
        bool v2146 = (v2144 == 0.0f);
        bool v2147 = (v2139 || v2146);
        float v2148 = (v2147 ? 0.0f : v2145);
        float v2149 = (v238 ? v2148 : v2053);
        float v2150 = mad(v2121, v2121, v2137);
        float v2151 = (v238 ? v2150 : v2040);
        float v2152 = (v2124 * v507);
        bool v2153 = (v507 == 0.0f);
        bool v2154 = (v2139 || v2153);
        float v2155 = (v2154 ? 0.0f : v2152);
        float v2156 = (v238 ? v2155 : v2105);
        bool v2157 = (v2135 && v238);
        float v2158 = (asfloat(0x80000000u) - v2134);
        float v2159 = (v2157 ? v2134 : v2158);
        float v2160 = asfloat(v1884);
        float v2161 = (v238 ? v2159 : v2160);
        float v2162 = rsqrt(v2151);
        float v2163 = (v238 ? v2162 : v2040);
        int v2164 = asint(v2163);
        float v2165 = mad(v537, v2073, v2161);
        float v2166 = (v238 ? v2165 : v2160);
        float v2167 = (v2163 * v2111);
        bool v2168 = (v2163 == 0.0f);
        bool v2169 = (v2111 == 0.0f);
        bool v2170 = (v2168 || v2169);
        float v2171 = (v2170 ? 0.0f : v2167);
        float v2172 = (v238 ? v2171 : v2039);
        float v2173 = (v2163 * v2116);
        bool v2174 = (v2116 == 0.0f);
        bool v2175 = (v2168 || v2174);
        float v2176 = (v2175 ? 0.0f : v2173);
        float v2177 = (v238 ? v2176 : v2050);
        int v2178 = asint(v2177);
        float v2179 = (v2163 * v2121);
        bool v2180 = (v2121 == 0.0f);
        bool v2181 = (v2168 || v2180);
        float v2182 = (v2181 ? 0.0f : v2179);
        float v2183 = (v238 ? v2182 : v2037);
        bool v2184 = (v1935 && v238);
        int v2185 = (v2184 ? -1082130432 : 1065353216);
        int v2186 = (v238 ? v2185 : v2122);
        float v2187 = (v2143 * v2172);
        bool v2188 = (v2143 == 0.0f);
        bool v2189 = (v2172 == 0.0f);
        bool v2190 = (v2188 || v2189);
        float v2191 = (v2190 ? 0.0f : v2187);
        float v2192 = (v238 ? v2191 : 0.0f);
        int v2193 = asint(v2192);
        float v2194 = (v542 * v2073);
        bool v2195 = (v542 == 0.0f);
        bool v2196 = (v2195 || v2100);
        float v2197 = (v2196 ? 0.0f : v2194);
        float v2198 = (v238 ? v2197 : v2039);
        int v2199 = asint(v2198);
        float v2200 = asfloat(v2186);
        float v2201 = (v2200 * v472);
        bool v2202 = (v2200 == 0.0f);
        bool v2203 = (v2202 || v495);
        float v2204 = (v2203 ? 0.0f : v2201);
        v2205 = (v238 ? v2204 : v506);
        int v2206 = asint(v2205);
        float v2207 = (asfloat(0x80000000u) - v2192);
        float v2208 = mad(v2149, v2177, v2207);
        float v2209 = (v238 ? v2208 : 0.0f);
        bool v2210 = (0.0f <= v2198);
        int v2211 = int(uint(v558) << (uint(6) & 31u));
        int v2212 = (v238 ? v2211 : v2178);
        bool v2213 = (15 < v1889);
        int v2214 = (v2213 ? 15 : v1889);
        int v2215 = (v238 ? v2214 : v2193);
        int v2216 = (v238 ? v2206 : v558);
        float v2217 = (asfloat(0x80000000u) - v2156);
        float v2218 = mad(v2217, v2183, v2209);
        float v2219 = (v238 ? v2218 : 0.0f);
        bool v2220 = (v2210 && v238);
        float v2221 = (v2220 ? v2134 : v2158);
        float v2222 = (v238 ? v2221 : v1893);
        int v2223 = int(uint(v2212) | uint(v2076));
        int v2224 = int(uint(v2223) | uint(v2215));
        v2225 = (v238 ? v2224 : v2199);
        float v2226 = (asfloat(0xbf7eb852u) + v2219);
        float v2227 = (v238 ? v2226 : 0.0f);
        float v2228 = mad(v542, v2073, v2222);
        float v2229 = (v238 ? v2228 : v1893);
        v2230 = (v238 ? v2224 : v2074);
        v2231 = (v238 ? v2224 : v2018);
        float v2232 = (asfloat(0x4348000du) * v2227);
        float v2233 = saturate(v2232);
        v2234 = (v238 ? v2233 : 0.0f);
        v2235 = asint(v2234);
        v2236 = (v238 ? v2224 : v2164);
        float v2237 = mad(v2229, 0.5f, 0.5f);
        float v2238 = asfloat(v1889);
        v2239 = (v238 ? v2237 : v2238);
        float v2240 = mad(v2166, 0.5f, 0.5f);
        v2241 = (v238 ? v2240 : v2053);
        v2242 = asfloat(v2216);
        v2243 = (v238 ? v2204 : v414);
        v2244 = (v238 ? v2204 : 0.0f);
        int v2245 = int(uint(v14) + uint(512));
        int v2246 = int(uint(v2245) >> (uint(5) & 31u));
        int v2247 = int(uint(v2246) << (uint(2) & 31u));
        int4 v2248 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2247)))), 0, 0, 0);
        int v2249 = v2248.x;
        int v2250 = int(uint(v2249) & uint(-805306369));
        v2251 = int(min(uint(v2250), NULL_SLOT));
        if (v238)
        {
            _act_2254 = true;
        }
        else
        {
            _act_2255 = true;
        }
    }
    if (_act_2254)
    {
        RWTexture2D<float4> _h_45_2253 = ResourceDescriptorHeap[uint(v2251)];
        _h_45_2253[uint2(uint(v16), uint(v18))] = float4(v2205, v2242, v2243, v2244);
        _act_2255 = true;
    }
    if (_act_2255)
    {
        v2256 = asfloat(v2069);
        v2257 = (v238 ? 0.0f : v2105);
        int v2258 = int(uint(v14) + uint(576));
        int v2259 = int(uint(v2258) >> (uint(5) & 31u));
        int v2260 = int(uint(v2259) << (uint(2) & 31u));
        int4 v2261 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2260)))), 0, 0, 0);
        int v2262 = v2261.x;
        int v2263 = int(uint(v2262) & uint(-805306369));
        v2264 = int(min(uint(v2263), NULL_SLOT));
        if (v238)
        {
            _act_2267 = true;
        }
        else
        {
            _act_2268 = true;
        }
    }
    if (_act_2267)
    {
        RWTexture2D<float4> _h_47_2266 = ResourceDescriptorHeap[uint(v2264)];
        _h_47_2266[uint2(uint(v16), uint(v18))] = float4(v2239, v2241, v2256, v2257);
        _act_2268 = true;
    }
    if (_act_2268)
    {
        v2269 = asfloat(v2225);
        v2270 = asfloat(v2236);
        v2271 = asfloat(v2231);
        v2272 = asfloat(v2230);
        int v2273 = int(uint(v14) + uint(544));
        int v2274 = int(uint(v2273) >> (uint(5) & 31u));
        int v2275 = int(uint(v2274) << (uint(2) & 31u));
        int4 v2276 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2275)))), 0, 0, 0);
        int v2277 = v2276.x;
        int v2278 = int(uint(v2277) & uint(-805306369));
        v2279 = int(min(uint(v2278), NULL_SLOT));
        if (v238)
        {
            _act_2282 = true;
        }
        else
        {
            _act_2283 = true;
        }
    }
    if (_act_2282)
    {
        RWTexture2D<float4> _h_49_2281 = ResourceDescriptorHeap[uint(v2279)];
        _h_49_2281[uint2(uint(v16), uint(v18))] = float4(v2269, v2270, v2271, v2272);
        _act_2283 = true;
    }
    if (_act_2283)
    {
        bool v2284 = (!v1935);
        bool v2285 = (v2284 || v235);
        if (v2285)
        {
            int _phi_2605_2606 = v543;
            v2606 = _phi_2605_2606;
            _act_2605 = true;
        }
        else
        {
            _act_2286 = true;
        }
    }
    if (_act_2286)
    {
        int v2287 = int(uint(v14) + uint(352));
        int v2288 = int(uint(v2287) >> (uint(5) & 31u));
        int v2289 = int(uint(v2288) << (uint(2) & 31u));
        int4 v2290 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2289)))), 0, 0, 0);
        int v2291 = v2290.x;
        int v2292 = int(uint(v2291) & uint(-805306369));
        int v2293 = int(min(uint(v2292), NULL_SLOT));
        Texture2D<float4> _h_51_2295 = ResourceDescriptorHeap[uint(v2293)];
        float4 v2296 = _h_51_2295.Load(int3(v16, v18, 0));
        float v2297 = v2296.x;
        float v2298 = v2296.y;
        float v2299 = v2296.z;
        int v2300 = int(uint(v50) + uint(2560));
        int v2301 = int(uint(v2300) >> (uint(5) & 31u));
        int v2302 = int(uint(v2301) << (uint(2) & 31u));
        int4 v2303 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2302)))), 0, 0, 0);
        int v2304 = v2303.x;
        int v2305 = int(uint(v2304) & uint(-805306369));
        int v2306 = int(min(uint(v2305), NULL_SLOT));
        Texture2D<float4> _h_51_2308 = ResourceDescriptorHeap[uint(v2306)];
        float4 v2309 = _h_51_2308.Load(int3(0, 0, 0));
        float v2310 = v2309.x;
        int v2311 = int(uint(v50) + uint(3840));
        int v2312 = int(uint(v2311) >> (uint(5) & 31u));
        int v2313 = int(uint(v2312) << (uint(2) & 31u));
        int4 v2314 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2313)))), 0, 0, 0);
        int v2315 = v2314.x;
        bool v2316 = (v2315 < 0);
        int v2317 = int(uint(v2315) & uint(268435455));
        int v2318 = (v2316 ? int(HEAP_VIEW_SLOT) : v2317);
        int v2319 = int(uint(v2315) << (uint(4) & 31u));
        v2320 = (v2316 ? v2319 : 0);
        v2321 = int(min(uint(v2318), NULL_SLOT));
        int v2324 = int(uint(v2320) + uint(144));
        ByteAddressBuffer _h_51_2323 = ResourceDescriptorHeap[uint(v2321)];
        int4 v2325 = _sload4(asint(_h_51_2323.Load4(uint(v2324))));
        int v2326 = v2325.x;
        float v2327 = (v396 * v2298);
        bool v2328 = (v2298 == 0.0f);
        bool v2329 = (v399 || v2328);
        float v2330 = (v2329 ? 0.0f : v2327);
        float v2331 = (v396 * v2297);
        bool v2332 = (v2297 == 0.0f);
        bool v2333 = (v399 || v2332);
        float v2334 = (v2333 ? 0.0f : v2331);
        float v2335 = (v396 * v2299);
        bool v2336 = (v2299 == 0.0f);
        bool v2337 = (v399 || v2336);
        float v2338 = (v2337 ? 0.0f : v2335);
        float v2339 = asfloat(v2326);
        float v2340 = (v2339 * v2310);
        bool v2341 = (v2339 == 0.0f);
        bool v2342 = (v2310 == 0.0f);
        bool v2343 = (v2341 || v2342);
        v2344 = (v2343 ? 0.0f : v2340);
        float v2345 = (asfloat(0x3f372474u) * v2330);
        float v2346 = mad(asfloat(0x3e59999au), v2334, v2345);
        float v2347 = mad(asfloat(0x3d93a92au), v2338, v2346);
        float v2348 = mad(v2344, v2347, 1.0f);
        float v2349 = (1.0f / v2348);
        float v2350 = (v2349 * v2330);
        bool v2351 = (v2349 == 0.0f);
        bool v2352 = (v2330 == 0.0f);
        bool v2353 = (v2351 || v2352);
        v2354 = (v2353 ? 0.0f : v2350);
        float v2355 = (v2349 * v2334);
        bool v2356 = (v2334 == 0.0f);
        bool v2357 = (v2351 || v2356);
        v2358 = (v2357 ? 0.0f : v2355);
        float v2359 = (v2349 * v2338);
        bool v2360 = (v2338 == 0.0f);
        bool v2361 = (v2351 || v2360);
        v2362 = (v2361 ? 0.0f : v2359);
        bool v2363 = (0.0f < v1887);
        if (v2363)
        {
            _act_2364 = true;
        }
        else
        {
            float _phi_2487_2488 = v2362;
            float _phi_2487_2489 = v2354;
            float _phi_2487_2490 = v2358;
            v2488 = _phi_2487_2488;
            v2489 = _phi_2487_2489;
            v2490 = _phi_2487_2490;
            _act_2487 = true;
        }
    }
    if (_act_2364)
    {
        float v2365 = asfloat(v1873);
        bool v2366 = (0.0f < v2365);
        int v2367 = int(uint(v14) + uint(160));
        int v2368 = int(uint(v2367) >> (uint(5) & 31u));
        int v2369 = int(uint(v2368) << (uint(2) & 31u));
        int4 v2370 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2369)))), 0, 0, 0);
        int v2371 = v2370.x;
        int v2372 = int(uint(v2371) & uint(-805306369));
        int v2373 = int(min(uint(v2372), NULL_SLOT));
        Texture2D<float4> _h_52_2375 = ResourceDescriptorHeap[uint(v2373)];
        float4 v2378 = _h_52_2375.GatherRed(_s1, float2(v612, v619));
        float v2379 = v2378.x;
        float v2380 = v2378.y;
        float v2381 = v2378.z;
        float v2382 = v2378.w;
        float4 v2383 = _h_52_2375.GatherGreen(_s1, float2(v612, v619));
        float v2384 = v2383.x;
        float v2385 = v2383.y;
        float v2386 = v2383.z;
        float v2387 = v2383.w;
        float4 v2388 = _h_52_2375.GatherBlue(_s1, float2(v612, v619));
        float v2389 = v2388.x;
        float v2390 = v2388.y;
        float v2391 = v2388.z;
        float v2392 = v2388.w;
        float v2393 = asfloat(v1877);
        bool v2394 = (0.0f < v2393);
        bool v2395 = (0.0f < v1886);
        bool v2396 = (0.0f < v1883);
        float v2397 = (v2394 ? v2381 : 0.0f);
        float v2398 = (v2397 * v2393);
        bool v2399 = (v2397 == 0.0f);
        bool v2400 = (v2393 == 0.0f);
        bool v2401 = (v2399 || v2400);
        float v2402 = (v2401 ? 0.0f : v2398);
        float v2403 = (v2394 ? v2386 : 0.0f);
        float v2404 = (v2403 * v2393);
        bool v2405 = (v2403 == 0.0f);
        bool v2406 = (v2405 || v2400);
        float v2407 = (v2406 ? 0.0f : v2404);
        int v2408 = int(uint(v50) + uint(1216));
        int v2409 = int(uint(v2408) >> (uint(5) & 31u));
        int v2410 = int(uint(v2409) << (uint(2) & 31u));
        int4 v2411 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2410)))), 0, 0, 0);
        int v2412 = v2411.x;
        bool v2413 = (v2412 < 0);
        int v2414 = int(uint(v2412) & uint(268435455));
        int v2415 = (v2413 ? int(HEAP_VIEW_SLOT) : v2414);
        int v2416 = int(uint(v2412) << (uint(4) & 31u));
        int v2417 = int(min(uint(v2415), NULL_SLOT));
        int v2420 = int(uint(v2412) >> (uint(26) & 31u));
        int v2421 = int(uint(v2420) & uint(12));
        int v2422 = (v2413 ? v2416 : v2421);
        ByteAddressBuffer _h_52_2419 = ResourceDescriptorHeap[uint(v2417)];
        int4 v2423 = int4(WaveReadLaneFirst(asint(_h_52_2419.Load(uint(v2422)))), 0, 0, 0);
        int v2424 = v2423.x;
        float v2425 = (v2366 ? v2382 : 0.0f);
        float v2426 = mad(v2425, v2365, v2402);
        float v2427 = (v2366 ? v2387 : 0.0f);
        float v2428 = mad(v2427, v2365, v2407);
        float v2429 = (v2395 ? v2380 : 0.0f);
        float v2430 = mad(v2429, v1886, v2426);
        float v2431 = (v2394 ? v2391 : 0.0f);
        float v2432 = (v2431 * v2393);
        bool v2433 = (v2431 == 0.0f);
        bool v2434 = (v2433 || v2400);
        float v2435 = (v2434 ? 0.0f : v2432);
        float v2436 = (v2395 ? v2385 : 0.0f);
        float v2437 = mad(v2436, v1886, v2428);
        float v2438 = asfloat(v1888);
        float v2439 = (v1887 * v2438);
        bool v2440 = (v1887 == 0.0f);
        bool v2441 = (v2438 == 0.0f);
        bool v2442 = (v2440 || v2441);
        float v2443 = (v2442 ? 0.0f : v2439);
        float v2444 = (v2366 ? v2392 : 0.0f);
        float v2445 = mad(v2444, v2365, v2435);
        float v2446 = (v2396 ? v2384 : 0.0f);
        float v2447 = mad(v2446, v1883, v2437);
        float v2448 = (v2396 ? v2379 : 0.0f);
        float v2449 = mad(v2448, v1883, v2430);
        float v2450 = (v2443 * v2234);
        bool v2451 = (v2443 == 0.0f);
        bool v2452 = (v2234 == 0.0f);
        bool v2453 = (v2451 || v2452);
        float v2454 = (v2453 ? 0.0f : v2450);
        float v2455 = (v2395 ? v2390 : 0.0f);
        float v2456 = mad(v2455, v1886, v2445);
        float v2457 = asfloat(v2424);
        float v2458 = (v2457 * v2447);
        bool v2459 = (v2457 == 0.0f);
        bool v2460 = (v2447 == 0.0f);
        bool v2461 = (v2459 || v2460);
        float v2462 = (v2461 ? 0.0f : v2458);
        float v2463 = (v2457 * v2449);
        bool v2464 = (v2449 == 0.0f);
        bool v2465 = (v2459 || v2464);
        float v2466 = (v2465 ? 0.0f : v2463);
        float v2467 = (v2396 ? v2389 : 0.0f);
        float v2468 = mad(v2467, v1883, v2456);
        float v2469 = (v2457 * v2468);
        bool v2470 = (v2468 == 0.0f);
        bool v2471 = (v2459 || v2470);
        float v2472 = (v2471 ? 0.0f : v2469);
        float v2473 = (asfloat(0x3f372474u) * v2462);
        float v2474 = mad(asfloat(0x3e59999au), v2466, v2473);
        float v2475 = mad(asfloat(0x3d93a92au), v2472, v2474);
        float v2476 = mad(v2475, v2344, 1.0f);
        float v2477 = (1.0f / v2476);
        float v2478 = (asfloat(0x80000000u) - v2358);
        float v2479 = mad(v2466, v2477, v2478);
        float v2480 = (asfloat(0x80000000u) - v2354);
        float v2481 = mad(v2462, v2477, v2480);
        float v2482 = (asfloat(0x80000000u) - v2362);
        float v2483 = mad(v2472, v2477, v2482);
        float v2484 = mad(v2479, v2454, v2358);
        float v2485 = mad(v2481, v2454, v2354);
        float v2486 = mad(v2483, v2454, v2362);
        float _phi_2487_2488 = v2486;
        float _phi_2487_2489 = v2485;
        float _phi_2487_2490 = v2484;
        v2488 = _phi_2487_2488;
        v2489 = _phi_2487_2489;
        v2490 = _phi_2487_2490;
        _act_2487 = true;
    }
    if (_act_2487)
    {
        float v2491 = (asfloat(0x3f372474u) * v2489);
        int v2492 = int(uint(v2320) + uint(672));
        ByteAddressBuffer _h_53_2323 = ResourceDescriptorHeap[uint(v2321)];
        int4 v2493 = _sload4(asint(_h_53_2323.Load4(uint(v2492))));
        int v2494 = v2493.x;
        float v2495 = mad(asfloat(0x3e59999au), v2490, v2491);
        float v2496 = mad(asfloat(0x3d93a92au), v2488, v2495);
        float v2497 = (asfloat(0x80000000u) - v2496);
        float v2498 = mad(v2497, v2344, 1.0f);
        float v2499 = (1.0f / v2498);
        bool v2500 = (v2494 == 0);
        float v2501 = (v2499 * v2490);
        bool v2502 = (v2499 == 0.0f);
        bool v2503 = (v2490 == 0.0f);
        bool v2504 = (v2502 || v2503);
        float v2505 = (v2504 ? 0.0f : v2501);
        float v2506 = (v2499 * v2489);
        bool v2507 = (v2489 == 0.0f);
        bool v2508 = (v2502 || v2507);
        float v2509 = (v2508 ? 0.0f : v2506);
        float v2510 = (v2499 * v2488);
        bool v2511 = (v2488 == 0.0f);
        bool v2512 = (v2502 || v2511);
        float v2513 = (v2512 ? 0.0f : v2510);
        float v2514 = (v1894 * v2505);
        bool v2515 = (v2505 == 0.0f);
        bool v2516 = (v1897 || v2515);
        v2517 = (v2516 ? 0.0f : v2514);
        v2518 = asint(v2517);
        float v2519 = (v1894 * v2509);
        bool v2520 = (v2509 == 0.0f);
        bool v2521 = (v1897 || v2520);
        v2522 = (v2521 ? 0.0f : v2519);
        v2523 = asint(v2522);
        float v2524 = (v1894 * v2513);
        bool v2525 = (v2513 == 0.0f);
        bool v2526 = (v1897 || v2525);
        v2527 = (v2526 ? 0.0f : v2524);
        v2528 = asint(v2527);
        if (v2500)
        {
            _act_2585 = true;
        }
        else
        {
            _act_2529 = true;
        }
    }
    if (_act_2529)
    {
        float v2530 = min(v2517, 0.0f);
        float v2531 = max(v2517, 0.0f);
        float v2532 = min(v2531, asfloat(0x477f8000u));
        float v2533 = max(v2530, v2532);
        float v2534 = min(v2530, asfloat(0x477f8000u));
        int v2535 = int(uint(v2518) & uint(2147483647));
        bool v2536 = (uint(v2535) > uint(2139095040));
        float v2537 = (v2536 ? v2534 : v2533);
        float v2538 = min(v2522, 0.0f);
        float v2539 = max(v2522, 0.0f);
        float v2540 = min(v2539, asfloat(0x477f8000u));
        float v2541 = max(v2538, v2540);
        float v2542 = min(v2538, asfloat(0x477f8000u));
        int v2543 = int(uint(v2523) & uint(2147483647));
        bool v2544 = (uint(v2543) > uint(2139095040));
        float v2545 = (v2544 ? v2542 : v2541);
        float v2546 = min(v2527, 0.0f);
        float v2547 = max(v2527, 0.0f);
        float v2548 = min(v2547, asfloat(0x477f8000u));
        float v2549 = max(v2546, v2548);
        float v2550 = min(v2546, asfloat(0x477f8000u));
        int v2551 = int(uint(v2528) & uint(2147483647));
        bool v2552 = (uint(v2551) > uint(2139095040));
        float v2553 = (v2552 ? v2550 : v2549);
        float v2554 = max(asfloat(0x37800000u), v2537);
        float v2555 = max(v2554, v2545);
        float v2556 = max(v2555, v2553);
        int v2557 = asint(v2556);
        int v2558 = int(uint(125845504) + uint(v2557));
        int v2559 = int(uint(2139095040) & uint(v2558));
        float v2560 = asfloat(v2559);
        float v2561 = (v2560 + v2545);
        int v2562 = asint(v2561);
        float v2563 = (v2560 + v2537);
        int v2564 = asint(v2563);
        float v2565 = (v2560 + v2553);
        int v2566 = asint(v2565);
        int v2567 = int(uint(v2559) << (uint(4) & 31u));
        int v2568 = int(uint(v2567) + uint(268435456));
        int v2569 = int(uint(v2562) << (uint(9) & 31u));
        int v2570 = int(uint(511) & uint(v2564));
        int v2571 = int(uint(v2566) << (uint(18) & 31u));
        int v2572 = int(uint(v2571) | uint(v2568));
        int v2573 = int(uint(v2572) | uint(v2569));
        int v2574 = int(uint(v2573) | uint(v2570));
        float v2575 = asfloat(v2574);
        int v2576 = int(uint(v14) + uint(608));
        int v2577 = int(uint(v2576) >> (uint(5) & 31u));
        int v2578 = int(uint(v2577) << (uint(2) & 31u));
        int4 v2579 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2578)))), 0, 0, 0);
        int v2580 = v2579.x;
        int v2581 = int(uint(v2580) & uint(-805306369));
        int v2582 = int(min(uint(v2581), NULL_SLOT));
        RWTexture2D<float4> _h_54_2584 = ResourceDescriptorHeap[uint(v2582)];
        _h_54_2584[uint2(uint(v16), uint(v18))] = float4(v2575, v2575, v2575, v2575);
        _act_2595 = true;
    }
    if (_act_2585)
    {
        int v2586 = int(uint(v14) + uint(800));
        int v2587 = int(uint(v2586) >> (uint(5) & 31u));
        int v2588 = int(uint(v2587) << (uint(2) & 31u));
        int4 v2589 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2588)))), 0, 0, 0);
        int v2590 = v2589.x;
        int v2591 = int(uint(v2590) & uint(-805306369));
        int v2592 = int(min(uint(v2591), NULL_SLOT));
        RWTexture2D<float4> _h_55_2594 = ResourceDescriptorHeap[uint(v2592)];
        _h_55_2594[uint2(uint(v16), uint(v18))] = float4(v2517, v2522, v2527, 0.0f);
        _act_2595 = true;
    }
    if (_act_2595)
    {
        int v2596 = int(uint(v14) + uint(768));
        int v2597 = int(uint(v2596) >> (uint(5) & 31u));
        int v2598 = int(uint(v2597) << (uint(2) & 31u));
        int4 v2599 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2598)))), 0, 0, 0);
        int v2600 = v2599.x;
        int v2601 = int(uint(v2600) & uint(-805306369));
        int v2602 = int(min(uint(v2601), NULL_SLOT));
        RWTexture2D<float4> _h_56_2604 = ResourceDescriptorHeap[uint(v2602)];
        _h_56_2604[uint2(uint(v16), uint(v18))] = float4(v2517, v2522, v2527, 0.0f);
        int _phi_2605_2606 = v2518;
        v2606 = _phi_2605_2606;
        _act_2605 = true;
    }
    if (_act_2605)
    {
        int v2607 = int(uint(8) & uint(v1930));
        int v2608 = (v238 ? v2607 : v2606);
        v2609 = (0 == v2608);
        bool v2610 = (!v2609);
        bool v2611 = (v2610 || v235);
        if (v2611)
        {
            int _phi_2674_2675 = v613;
            int _phi_2674_2676 = v620;
            int _phi_2674_2677 = v2235;
            int _phi_2674_2678 = v1873;
            v2675 = _phi_2674_2675;
            v2676 = _phi_2674_2676;
            v2677 = _phi_2674_2677;
            v2678 = _phi_2674_2678;
            _act_2674 = true;
        }
        else
        {
            _act_2612 = true;
        }
    }
    if (_act_2612)
    {
        int v2613 = int(uint(v50) + uint(3840));
        int v2614 = int(uint(v2613) >> (uint(5) & 31u));
        int v2615 = int(uint(v2614) << (uint(2) & 31u));
        int4 v2616 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2615)))), 0, 0, 0);
        int v2617 = v2616.x;
        bool v2618 = (v2617 < 0);
        int v2619 = int(uint(v2617) & uint(268435455));
        int v2620 = (v2618 ? int(HEAP_VIEW_SLOT) : v2619);
        int v2621 = int(uint(v2617) << (uint(4) & 31u));
        int v2622 = (v2618 ? v2621 : 0);
        int v2623 = int(min(uint(v2620), NULL_SLOT));
        int v2626 = int(uint(v2622) + uint(672));
        ByteAddressBuffer _h_58_2625 = ResourceDescriptorHeap[uint(v2623)];
        int4 v2627 = _sload4(asint(_h_58_2625.Load4(uint(v2626))));
        int v2628 = v2627.x;
        bool v2629 = (v2628 == 0);
        if (v2629)
        {
            _act_2664 = true;
        }
        else
        {
            _act_2630 = true;
        }
    }
    if (_act_2630)
    {
        float v2631 = min(0.0f, 0.0f);
        float v2632 = max(0.0f, 0.0f);
        float v2633 = min(v2632, asfloat(0x477f8000u));
        float v2634 = max(v2631, v2633);
        float v2635 = max(asfloat(0x37800000u), v2634);
        float v2636 = max(v2635, v2634);
        float v2637 = max(v2634, v2636);
        int v2638 = asint(v2637);
        int v2639 = WaveReadLaneFirst(v2638);
        int v2640 = int(uint(v2639) + uint(125845504));
        int v2641 = int(uint(v2640) & uint(2139095040));
        float v2642 = asfloat(v2641);
        float v2643 = (v2642 + v2634);
        int v2644 = asint(v2643);
        int v2645 = int(uint(v2641) << (uint(4) & 31u));
        int v2646 = int(uint(v2645) + uint(268435456));
        int v2647 = WaveReadLaneFirst(v2644);
        int v2648 = int(uint(v2647) << (uint(18) & 31u));
        int v2649 = int(uint(v2647) << (uint(9) & 31u));
        int v2650 = int(uint(v2648) | uint(v2646));
        int v2651 = int(uint(v2647) & uint(511));
        int v2652 = int(uint(v2650) | uint(v2649));
        int v2653 = int(uint(v2652) | uint(v2651));
        float v2654 = asfloat(v2653);
        int v2655 = int(uint(v14) + uint(640));
        int v2656 = int(uint(v2655) >> (uint(5) & 31u));
        int v2657 = int(uint(v2656) << (uint(2) & 31u));
        int4 v2658 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2657)))), 0, 0, 0);
        int v2659 = v2658.x;
        int v2660 = int(uint(v2659) & uint(-805306369));
        int v2661 = int(min(uint(v2660), NULL_SLOT));
        RWTexture2D<float4> _h_59_2663 = ResourceDescriptorHeap[uint(v2661)];
        _h_59_2663[uint2(uint(v16), uint(v18))] = float4(v2654, v2654, v2654, v2654);
        int _phi_2674_2675 = v2653;
        int _phi_2674_2676 = v2653;
        int _phi_2674_2677 = v2653;
        int _phi_2674_2678 = v2653;
        v2675 = _phi_2674_2675;
        v2676 = _phi_2674_2676;
        v2677 = _phi_2674_2677;
        v2678 = _phi_2674_2678;
        _act_2674 = true;
    }
    if (_act_2664)
    {
        int v2665 = int(uint(v14) + uint(672));
        int v2666 = int(uint(v2665) >> (uint(5) & 31u));
        int v2667 = int(uint(v2666) << (uint(2) & 31u));
        int4 v2668 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2667)))), 0, 0, 0);
        int v2669 = v2668.x;
        int v2670 = int(uint(v2669) & uint(-805306369));
        int v2671 = int(min(uint(v2670), NULL_SLOT));
        RWTexture2D<float4> _h_60_2673 = ResourceDescriptorHeap[uint(v2671)];
        _h_60_2673[uint2(uint(v16), uint(v18))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        int _phi_2674_2675 = 0;
        int _phi_2674_2676 = 0;
        int _phi_2674_2677 = 0;
        int _phi_2674_2678 = 0;
        v2675 = _phi_2674_2675;
        v2676 = _phi_2674_2676;
        v2677 = _phi_2674_2677;
        v2678 = _phi_2674_2678;
        _act_2674 = true;
    }
    if (_act_2674)
    {
        bool v2679 = (v2609 || v235);
        if (v2679)
        {
            int _phi_3071_3072 = v2675;
            v3072 = _phi_3071_3072;
            _act_3071 = true;
        }
        else
        {
            _act_2680 = true;
        }
    }
    if (_act_2680)
    {
        int v2681 = int(uint(v14) + uint(96));
        int v2682 = int(uint(v2681) >> (uint(5) & 31u));
        int v2683 = int(uint(v2682) << (uint(2) & 31u));
        int4 v2684 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2683)))), 0, 0, 0);
        int v2685 = v2684.x;
        int v2686 = int(uint(v2685) & uint(-805306369));
        int v2687 = int(min(uint(v2686), NULL_SLOT));
        Texture2D<float4> _h_62_2689 = ResourceDescriptorHeap[uint(v2687)];
        float4 v2690 = _h_62_2689.Load(int3(v16, v18, 0));
        float v2691 = v2690.x;
        float v2692 = v2690.y;
        float v2693 = v2690.z;
        float v2694 = (v396 * v2692);
        bool v2695 = (v2692 == 0.0f);
        bool v2696 = (v399 || v2695);
        v2697 = (v2696 ? 0.0f : v2694);
        float v2698 = (v396 * v2691);
        bool v2699 = (v2691 == 0.0f);
        bool v2700 = (v399 || v2699);
        v2701 = (v2700 ? 0.0f : v2698);
        float v2702 = (v396 * v2693);
        bool v2703 = (v2693 == 0.0f);
        bool v2704 = (v399 || v2703);
        v2705 = (v2704 ? 0.0f : v2702);
        bool v2706 = (0.0f < v1887);
        if (v2706)
        {
            _act_2707 = true;
        }
        else
        {
            float _phi_2969_2970 = v2697;
            float _phi_2969_2971 = v2701;
            float _phi_2969_2972 = v2705;
            v2970 = _phi_2969_2970;
            v2971 = _phi_2969_2971;
            v2972 = _phi_2969_2972;
            _act_2969 = true;
        }
    }
    if (_act_2707)
    {
        int v2708 = int(uint(v14) + uint(416));
        int v2709 = int(uint(v2708) >> (uint(5) & 31u));
        int v2710 = int(uint(v2709) << (uint(2) & 31u));
        int4 v2711 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2710)))), 0, 0, 0);
        int v2712 = v2711.x;
        int v2713 = int(uint(v2712) & uint(-805306369));
        int v2714 = int(min(uint(v2713), NULL_SLOT));
        float v2719 = asfloat(v2675);
        float v2720 = asfloat(v2676);
        Texture2D<float4> _h_63_2716 = ResourceDescriptorHeap[uint(v2714)];
        float4 v2721 = _h_63_2716.GatherGreen(_s1, float2(v2719, v2720));
        float v2722 = v2721.x;
        float v2723 = v2721.y;
        float v2724 = v2721.z;
        float v2725 = v2721.w;
        float4 v2726 = _h_63_2716.GatherRed(_s1, float2(v2719, v2720));
        float v2727 = v2726.x;
        float v2728 = v2726.y;
        float v2729 = v2726.z;
        float v2730 = v2726.w;
        float4 v2731 = _h_63_2716.GatherBlue(_s1, float2(v2719, v2720));
        float v2732 = v2731.x;
        float v2733 = v2731.y;
        float v2734 = v2731.z;
        float v2735 = v2731.w;
        int v2736 = int(uint(v50) + uint(3840));
        int v2737 = int(uint(v2736) >> (uint(5) & 31u));
        int v2738 = int(uint(v2737) << (uint(2) & 31u));
        int4 v2739 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2738)))), 0, 0, 0);
        int v2740 = v2739.x;
        bool v2741 = (v2740 < 0);
        int v2742 = int(uint(v2740) & uint(268435455));
        int v2743 = (v2741 ? int(HEAP_VIEW_SLOT) : v2742);
        int v2744 = int(uint(v2740) << (uint(4) & 31u));
        int v2745 = (v2741 ? v2744 : 0);
        int v2746 = int(min(uint(v2743), NULL_SLOT));
        int v2749 = int(uint(v2745) + uint(144));
        ByteAddressBuffer _h_63_2748 = ResourceDescriptorHeap[uint(v2746)];
        int4 v2750 = _sload4(asint(_h_63_2748.Load4(uint(v2749))));
        int v2751 = v2750.x;
        int v2752 = int(uint(v50) + uint(2560));
        int v2753 = int(uint(v2752) >> (uint(5) & 31u));
        int v2754 = int(uint(v2753) << (uint(2) & 31u));
        int4 v2755 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2754)))), 0, 0, 0);
        int v2756 = v2755.x;
        int v2757 = int(uint(v2756) & uint(-805306369));
        int v2758 = int(min(uint(v2757), NULL_SLOT));
        Texture2D<float4> _h_63_2760 = ResourceDescriptorHeap[uint(v2758)];
        float4 v2761 = _h_63_2760.Load(int3(0, 0, 0));
        float v2762 = v2761.x;
        float v2763 = (v2724 + v2729);
        float v2764 = (v2725 + v2730);
        float v2765 = (v2723 + v2728);
        float v2766 = (v2722 + v2727);
        float v2767 = (v2763 + v2734);
        float v2768 = (v2764 + v2735);
        float v2769 = (v2766 + v2732);
        bool v2770 = (0.0f < v2767);
        float v2771 = (v2765 + v2733);
        bool v2772 = (0.0f < v2768);
        float v2773 = (v2770 ? 1.0f : 0.0f);
        float v2774 = asfloat(v1877);
        float v2775 = (v2773 * v2774);
        bool v2776 = (v2773 == 0.0f);
        bool v2777 = (v2774 == 0.0f);
        bool v2778 = (v2776 || v2777);
        float v2779 = (v2778 ? 0.0f : v2775);
        bool v2780 = (0.0f < v2771);
        float v2781 = (v2772 ? 1.0f : 0.0f);
        float v2782 = asfloat(v2678);
        float v2783 = (v2781 * v2782);
        bool v2784 = (v2781 == 0.0f);
        bool v2785 = (v2782 == 0.0f);
        bool v2786 = (v2784 || v2785);
        float v2787 = (v2786 ? 0.0f : v2783);
        bool v2788 = (0.0f < v2779);
        bool v2789 = (0.0f < v2787);
        float v2790 = (v2780 ? 1.0f : 0.0f);
        float v2791 = (v2790 * v1886);
        bool v2792 = (v2790 == 0.0f);
        bool v2793 = (v1886 == 0.0f);
        bool v2794 = (v2792 || v2793);
        float v2795 = (v2794 ? 0.0f : v2791);
        bool v2796 = (0.0f < v2795);
        float v2797 = (v2788 ? v2724 : 0.0f);
        float v2798 = (v2797 * v2779);
        bool v2799 = (v2797 == 0.0f);
        bool v2800 = (v2779 == 0.0f);
        bool v2801 = (v2799 || v2800);
        float v2802 = (v2801 ? 0.0f : v2798);
        float v2803 = (v2788 ? v2729 : 0.0f);
        float v2804 = (v2803 * v2779);
        bool v2805 = (v2803 == 0.0f);
        bool v2806 = (v2805 || v2800);
        float v2807 = (v2806 ? 0.0f : v2804);
        float v2808 = (v2788 ? v2734 : 0.0f);
        float v2809 = (v2808 * v2779);
        bool v2810 = (v2808 == 0.0f);
        bool v2811 = (v2810 || v2800);
        float v2812 = (v2811 ? 0.0f : v2809);
        bool v2813 = (0.0f < v2769);
        float v2814 = (v2789 ? v2725 : 0.0f);
        float v2815 = mad(v2814, v2787, v2802);
        float v2816 = (v2789 ? v2730 : 0.0f);
        float v2817 = mad(v2816, v2787, v2807);
        float v2818 = (v2789 ? v2735 : 0.0f);
        float v2819 = mad(v2818, v2787, v2812);
        float v2820 = (v2796 ? v2723 : 0.0f);
        float v2821 = mad(v2820, v2795, v2815);
        float v2822 = (asfloat(0x3f372474u) * v2697);
        float v2823 = (v2813 ? 1.0f : 0.0f);
        float v2824 = (v2823 * v1883);
        bool v2825 = (v2823 == 0.0f);
        bool v2826 = (v1883 == 0.0f);
        bool v2827 = (v2825 || v2826);
        float v2828 = (v2827 ? 0.0f : v2824);
        float v2829 = (v2796 ? v2728 : 0.0f);
        float v2830 = mad(v2829, v2795, v2817);
        float v2831 = (v2796 ? v2733 : 0.0f);
        float v2832 = mad(v2831, v2795, v2819);
        float v2833 = mad(v2781, v2782, v2779);
        float v2834 = mad(v2823, v1883, v2795);
        float v2835 = mad(asfloat(0x3e59999au), v2701, v2822);
        bool v2836 = (0.0f < v2828);
        float v2837 = asfloat(v2751);
        float v2838 = (v2837 * v2762);
        bool v2839 = (v2837 == 0.0f);
        bool v2840 = (v2762 == 0.0f);
        bool v2841 = (v2839 || v2840);
        v2842 = (v2841 ? 0.0f : v2838);
        float v2843 = (v2833 + v2834);
        float v2844 = mad(asfloat(0x3d93a92au), v2705, v2835);
        float v2845 = (1.0f / v2843);
        float v2846 = mad(v2842, v2844, 1.0f);
        float v2847 = (v2836 ? v2727 : 0.0f);
        float v2848 = mad(v2847, v2828, v2830);
        float v2849 = (v2836 ? v2722 : 0.0f);
        float v2850 = mad(v2849, v2828, v2821);
        float v2851 = (v2836 ? v2732 : 0.0f);
        float v2852 = mad(v2851, v2828, v2832);
        float v2853 = (1.0f / v2846);
        float v2854 = (v2848 * v2845);
        bool v2855 = (v2848 == 0.0f);
        bool v2856 = (v2845 == 0.0f);
        bool v2857 = (v2855 || v2856);
        v2858 = (v2857 ? 0.0f : v2854);
        float v2859 = (v2850 * v2845);
        bool v2860 = (v2850 == 0.0f);
        bool v2861 = (v2860 || v2856);
        v2862 = (v2861 ? 0.0f : v2859);
        float v2863 = (v2852 * v2845);
        bool v2864 = (v2852 == 0.0f);
        bool v2865 = (v2864 || v2856);
        v2866 = (v2865 ? 0.0f : v2863);
        bool v2867 = (0.0f < v2858);
        bool v2868 = (0.0f < v2862);
        bool v2869 = (0.0f < v2866);
        float v2870 = (v2853 * v2705);
        bool v2871 = (v2853 == 0.0f);
        bool v2872 = (v2705 == 0.0f);
        bool v2873 = (v2871 || v2872);
        v2874 = (v2873 ? 0.0f : v2870);
        float v2875 = (v2853 * v2697);
        bool v2876 = (v2697 == 0.0f);
        bool v2877 = (v2871 || v2876);
        v2878 = (v2877 ? 0.0f : v2875);
        float v2879 = (v2853 * v2701);
        bool v2880 = (v2701 == 0.0f);
        bool v2881 = (v2871 || v2880);
        v2882 = (v2881 ? 0.0f : v2879);
        bool v2883 = (!v2867);
        bool v2884 = (!v2868);
        bool v2885 = (v2884 && v2883);
        bool v2886 = (!v2869);
        bool v2887 = (v2886 && v2885);
        if (v2887)
        {
            float _phi_2946_2947 = v2878;
            float _phi_2946_2948 = v2874;
            float _phi_2946_2949 = v2882;
            v2947 = _phi_2946_2947;
            v2948 = _phi_2946_2948;
            v2949 = _phi_2946_2949;
            _act_2946 = true;
        }
        else
        {
            _act_2888 = true;
        }
    }
    if (_act_2888)
    {
        int v2889 = int(uint(v50) + uint(1216));
        int v2890 = int(uint(v2889) >> (uint(5) & 31u));
        int v2891 = int(uint(v2890) << (uint(2) & 31u));
        int4 v2892 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2891)))), 0, 0, 0);
        int v2893 = v2892.x;
        bool v2894 = (v2893 < 0);
        int v2895 = int(uint(v2893) & uint(268435455));
        int v2896 = (v2894 ? int(HEAP_VIEW_SLOT) : v2895);
        int v2897 = int(uint(v2893) << (uint(4) & 31u));
        int v2898 = int(min(uint(v2896), NULL_SLOT));
        int v2901 = int(uint(v2893) >> (uint(26) & 31u));
        int v2902 = int(uint(v2901) & uint(12));
        int v2903 = (v2894 ? v2897 : v2902);
        ByteAddressBuffer _h_64_2900 = ResourceDescriptorHeap[uint(v2898)];
        int4 v2904 = int4(WaveReadLaneFirst(asint(_h_64_2900.Load(uint(v2903)))), 0, 0, 0);
        int v2905 = v2904.x;
        float v2906 = asfloat(v1888);
        float v2907 = (v1887 * v2906);
        bool v2908 = (v1887 == 0.0f);
        bool v2909 = (v2906 == 0.0f);
        bool v2910 = (v2908 || v2909);
        float v2911 = (v2910 ? 0.0f : v2907);
        float v2912 = asfloat(v2677);
        float v2913 = (v2911 * v2912);
        bool v2914 = (v2911 == 0.0f);
        bool v2915 = (v2912 == 0.0f);
        bool v2916 = (v2914 || v2915);
        float v2917 = (v2916 ? 0.0f : v2913);
        float v2918 = asfloat(v2905);
        float v2919 = (v2918 * v2862);
        bool v2920 = (v2918 == 0.0f);
        bool v2921 = (v2862 == 0.0f);
        bool v2922 = (v2920 || v2921);
        float v2923 = (v2922 ? 0.0f : v2919);
        float v2924 = (v2918 * v2858);
        bool v2925 = (v2858 == 0.0f);
        bool v2926 = (v2920 || v2925);
        float v2927 = (v2926 ? 0.0f : v2924);
        float v2928 = (v2918 * v2866);
        bool v2929 = (v2866 == 0.0f);
        bool v2930 = (v2920 || v2929);
        float v2931 = (v2930 ? 0.0f : v2928);
        float v2932 = (asfloat(0x3f372474u) * v2923);
        float v2933 = mad(asfloat(0x3e59999au), v2927, v2932);
        float v2934 = mad(asfloat(0x3d93a92au), v2931, v2933);
        float v2935 = mad(v2934, v2842, 1.0f);
        float v2936 = (1.0f / v2935);
        float v2937 = (asfloat(0x80000000u) - v2878);
        float v2938 = mad(v2923, v2936, v2937);
        float v2939 = (asfloat(0x80000000u) - v2882);
        float v2940 = mad(v2927, v2936, v2939);
        float v2941 = mad(v2938, v2917, v2878);
        float v2942 = (asfloat(0x80000000u) - v2874);
        float v2943 = mad(v2931, v2936, v2942);
        float v2944 = mad(v2940, v2917, v2882);
        float v2945 = mad(v2943, v2917, v2874);
        float _phi_2946_2947 = v2941;
        float _phi_2946_2948 = v2945;
        float _phi_2946_2949 = v2944;
        v2947 = _phi_2946_2947;
        v2948 = _phi_2946_2948;
        v2949 = _phi_2946_2949;
        _act_2946 = true;
    }
    if (_act_2946)
    {
        float v2950 = (asfloat(0x3f372474u) * v2947);
        float v2951 = mad(asfloat(0x3e59999au), v2949, v2950);
        float v2952 = mad(asfloat(0x3d93a92au), v2948, v2951);
        float v2953 = (asfloat(0x80000000u) - v2952);
        float v2954 = mad(v2953, v2842, 1.0f);
        float v2955 = (1.0f / v2954);
        float v2956 = (v2955 * v2949);
        bool v2957 = (v2955 == 0.0f);
        bool v2958 = (v2949 == 0.0f);
        bool v2959 = (v2957 || v2958);
        float v2960 = (v2959 ? 0.0f : v2956);
        float v2961 = (v2955 * v2947);
        bool v2962 = (v2947 == 0.0f);
        bool v2963 = (v2957 || v2962);
        float v2964 = (v2963 ? 0.0f : v2961);
        float v2965 = (v2955 * v2948);
        bool v2966 = (v2948 == 0.0f);
        bool v2967 = (v2957 || v2966);
        float v2968 = (v2967 ? 0.0f : v2965);
        float _phi_2969_2970 = v2964;
        float _phi_2969_2971 = v2960;
        float _phi_2969_2972 = v2968;
        v2970 = _phi_2969_2970;
        v2971 = _phi_2969_2971;
        v2972 = _phi_2969_2972;
        _act_2969 = true;
    }
    if (_act_2969)
    {
        int v2973 = int(uint(v50) + uint(3840));
        int v2974 = int(uint(v2973) >> (uint(5) & 31u));
        int v2975 = int(uint(v2974) << (uint(2) & 31u));
        int4 v2976 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v2975)))), 0, 0, 0);
        int v2977 = v2976.x;
        bool v2978 = (v2977 < 0);
        int v2979 = int(uint(v2977) & uint(268435455));
        int v2980 = (v2978 ? int(HEAP_VIEW_SLOT) : v2979);
        int v2981 = int(uint(v2977) << (uint(4) & 31u));
        int v2982 = (v2978 ? v2981 : 0);
        int v2983 = int(min(uint(v2980), NULL_SLOT));
        int v2986 = int(uint(v2982) + uint(672));
        ByteAddressBuffer _h_66_2985 = ResourceDescriptorHeap[uint(v2983)];
        int4 v2987 = _sload4(asint(_h_66_2985.Load4(uint(v2986))));
        int v2988 = v2987.x;
        float v2989 = (v1894 * v2971);
        bool v2990 = (v2971 == 0.0f);
        bool v2991 = (v1897 || v2990);
        v2992 = (v2991 ? 0.0f : v2989);
        v2993 = asint(v2992);
        float v2994 = (v1894 * v2970);
        bool v2995 = (v2970 == 0.0f);
        bool v2996 = (v1897 || v2995);
        v2997 = (v2996 ? 0.0f : v2994);
        v2998 = asint(v2997);
        float v2999 = (v1894 * v2972);
        bool v3000 = (v2972 == 0.0f);
        bool v3001 = (v1897 || v3000);
        v3002 = (v3001 ? 0.0f : v2999);
        v3003 = asint(v3002);
        bool v3004 = (v2988 == 0);
        if (v3004)
        {
            _act_3061 = true;
        }
        else
        {
            _act_3005 = true;
        }
    }
    if (_act_3005)
    {
        float v3006 = min(v2992, 0.0f);
        float v3007 = max(v2992, 0.0f);
        float v3008 = min(v3007, asfloat(0x477f8000u));
        float v3009 = max(v3006, v3008);
        float v3010 = min(v3006, asfloat(0x477f8000u));
        int v3011 = int(uint(v2993) & uint(2147483647));
        bool v3012 = (uint(v3011) > uint(2139095040));
        float v3013 = (v3012 ? v3010 : v3009);
        float v3014 = min(v2997, 0.0f);
        float v3015 = max(v2997, 0.0f);
        float v3016 = min(v3015, asfloat(0x477f8000u));
        float v3017 = max(v3014, v3016);
        float v3018 = min(v3014, asfloat(0x477f8000u));
        int v3019 = int(uint(v2998) & uint(2147483647));
        bool v3020 = (uint(v3019) > uint(2139095040));
        float v3021 = (v3020 ? v3018 : v3017);
        float v3022 = min(v3002, 0.0f);
        float v3023 = max(v3002, 0.0f);
        float v3024 = min(v3023, asfloat(0x477f8000u));
        float v3025 = max(v3022, v3024);
        float v3026 = min(v3022, asfloat(0x477f8000u));
        int v3027 = int(uint(v3003) & uint(2147483647));
        bool v3028 = (uint(v3027) > uint(2139095040));
        float v3029 = (v3028 ? v3026 : v3025);
        float v3030 = max(asfloat(0x37800000u), v3013);
        float v3031 = max(v3030, v3021);
        float v3032 = max(v3031, v3029);
        int v3033 = asint(v3032);
        int v3034 = int(uint(125845504) + uint(v3033));
        int v3035 = int(uint(2139095040) & uint(v3034));
        float v3036 = asfloat(v3035);
        float v3037 = (v3036 + v3021);
        int v3038 = asint(v3037);
        float v3039 = (v3036 + v3013);
        int v3040 = asint(v3039);
        float v3041 = (v3036 + v3029);
        int v3042 = asint(v3041);
        int v3043 = int(uint(v3035) << (uint(4) & 31u));
        int v3044 = int(uint(v3043) + uint(268435456));
        int v3045 = int(uint(v3038) << (uint(9) & 31u));
        int v3046 = int(uint(511) & uint(v3040));
        int v3047 = int(uint(v3042) << (uint(18) & 31u));
        int v3048 = int(uint(v3047) | uint(v3044));
        int v3049 = int(uint(v3048) | uint(v3045));
        int v3050 = int(uint(v3049) | uint(v3046));
        float v3051 = asfloat(v3050);
        int v3052 = int(uint(v14) + uint(640));
        int v3053 = int(uint(v3052) >> (uint(5) & 31u));
        int v3054 = int(uint(v3053) << (uint(2) & 31u));
        int4 v3055 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3054)))), 0, 0, 0);
        int v3056 = v3055.x;
        int v3057 = int(uint(v3056) & uint(-805306369));
        int v3058 = int(min(uint(v3057), NULL_SLOT));
        RWTexture2D<float4> _h_67_3060 = ResourceDescriptorHeap[uint(v3058)];
        _h_67_3060[uint2(uint(v16), uint(v18))] = float4(v3051, v3051, v3051, v3051);
        int _phi_3071_3072 = v3050;
        v3072 = _phi_3071_3072;
        _act_3071 = true;
    }
    if (_act_3061)
    {
        int v3062 = int(uint(v14) + uint(672));
        int v3063 = int(uint(v3062) >> (uint(5) & 31u));
        int v3064 = int(uint(v3063) << (uint(2) & 31u));
        int4 v3065 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3064)))), 0, 0, 0);
        int v3066 = v3065.x;
        int v3067 = int(uint(v3066) & uint(-805306369));
        int v3068 = int(min(uint(v3067), NULL_SLOT));
        RWTexture2D<float4> _h_68_3070 = ResourceDescriptorHeap[uint(v3068)];
        _h_68_3070[uint2(uint(v16), uint(v18))] = float4(v2992, v2997, v3002, 0.0f);
        int _phi_3071_3072 = v2993;
        v3072 = _phi_3071_3072;
        _act_3071 = true;
    }
    if (_act_3071)
    {
        int v3073 = int(uint(v18) | uint(v16));
        int v3074 = (v238 ? v3073 : v3072);
        int v3075 = int(uint(1) & uint(v3074));
        int v3076 = (v238 ? v3075 : v3072);
        bool v3077 = (0 == v3076);
        bool v3078 = (!v3077);
        bool v3079 = (v3078 || v235);
        if (v3079)
        {
            int _phi_3191_3192 = v16;
            int _phi_3191_3193 = v18;
            v3192 = _phi_3191_3192;
            v3193 = _phi_3191_3193;
            _act_3191 = true;
        }
        else
        {
            _act_3080 = true;
        }
    }
    if (_act_3080)
    {
        int v3081 = int(uint(v16) >> (uint(1) & 31u));
        int v3082 = int(uint(v18) >> (uint(1) & 31u));
        float v3083 = max(v589, v589);
        float v3084 = saturate(v3083);
        float v3085 = max(v593, v593);
        float v3086 = saturate(v3085);
        bool v3087 = (v3084 == v589);
        int v3088 = int(uint(v14) + uint(384));
        int v3089 = int(uint(v3088) >> (uint(5) & 31u));
        int v3090 = int(uint(v3089) << (uint(2) & 31u));
        int4 v3091 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3090)))), 0, 0, 0);
        int v3092 = v3091.x;
        int v3093 = int(uint(v3092) & uint(-805306369));
        int v3094 = int(min(uint(v3093), NULL_SLOT));
        Texture2D<uint4> _h_70_3096 = ResourceDescriptorHeap[uint(v3094)];
        int4 v3097 = int4(_h_70_3096.Load(int3(v3081, v3082, 0)));
        int v3098 = v3097.x;
        bool v3099 = (v3086 == v593);
        int v3100 = int(uint(63) & uint(v3098));
        int v3101 = int(uint(v3098) >> (uint(6) & 31u));
        int v3102 = int(uint(v3101) & uint(31));
        int v3103 = int(uint(v3098) >> (uint(11) & 31u));
        int v3104 = int(uint(v3103) & uint(31));
        int v3105 = int(uint(v3100) & uint(255));
        float v3106 = float(uint(v3105));
        int v3107 = int(uint(v3102) & uint(255));
        float v3108 = float(uint(v3107));
        int v3109 = int(uint(v3104) & uint(255));
        float v3110 = float(uint(v3109));
        float v3111 = (asfloat(0x3c820821u) * v3106);
        v3112 = saturate(v3111);
        float v3113 = (asfloat(0x3d042108u) * v3108);
        v3114 = saturate(v3113);
        float v3115 = (asfloat(0x3d042108u) * v3110);
        v3116 = saturate(v3115);
        bool v3117 = (!v3087);
        bool v3118 = (!v3099);
        bool v3119 = (v3118 || v3117);
        if (v3119)
        {
            float _phi_3161_3162 = v3112;
            float _phi_3161_3163 = v3116;
            float _phi_3161_3164 = v3114;
            v3162 = _phi_3161_3162;
            v3163 = _phi_3161_3163;
            v3164 = _phi_3161_3164;
            _act_3161 = true;
        }
        else
        {
            _act_3120 = true;
        }
    }
    if (_act_3120)
    {
        float v3121 = (0.5f * v596);
        float v3122 = (0.5f * v598);
        float v3123 = round(v3121);
        float v3124 = round(v3122);
        int v3125 = int(uint(v3123));
        int v3126 = int(uint(v3124));
        int v3127 = int(uint(v14) + uint(320));
        int v3128 = int(uint(v3127) >> (uint(5) & 31u));
        int v3129 = int(uint(v3128) << (uint(2) & 31u));
        int4 v3130 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3129)))), 0, 0, 0);
        int v3131 = v3130.x;
        int v3132 = int(uint(v3131) & uint(-805306369));
        int v3133 = int(min(uint(v3132), NULL_SLOT));
        Texture2D<uint4> _h_71_3135 = ResourceDescriptorHeap[uint(v3133)];
        int4 v3136 = int4(_h_71_3135.Load(int3(v3125, v3126, 0)));
        int v3137 = v3136.x;
        int v3138 = int(uint(v3137) >> (uint(6) & 31u));
        int v3139 = int(uint(v3138) & uint(31));
        int v3140 = int(uint(v3137) >> (uint(11) & 31u));
        int v3141 = int(uint(v3140) & uint(31));
        int v3142 = int(uint(63) & uint(v3137));
        int v3143 = int(uint(v3139) & uint(255));
        float v3144 = float(uint(v3143));
        int v3145 = int(uint(v3141) & uint(255));
        float v3146 = float(uint(v3145));
        int v3147 = int(uint(v3142) & uint(255));
        float v3148 = float(uint(v3147));
        float v3149 = (asfloat(0x3d042108u) * v3144);
        float v3150 = saturate(v3149);
        float v3151 = (asfloat(0x3d042108u) * v3146);
        float v3152 = saturate(v3151);
        float v3153 = (asfloat(0x3c820821u) * v3148);
        float v3154 = saturate(v3153);
        float v3155 = (v3150 - v3114);
        float v3156 = (v3152 - v3116);
        float v3157 = (v3154 - v3112);
        float v3158 = mad(v3155, v1887, v3114);
        float v3159 = mad(v3156, v1887, v3116);
        float v3160 = mad(v3157, v1887, v3112);
        float _phi_3161_3162 = v3160;
        float _phi_3161_3163 = v3159;
        float _phi_3161_3164 = v3158;
        v3162 = _phi_3161_3162;
        v3163 = _phi_3161_3163;
        v3164 = _phi_3161_3164;
        _act_3161 = true;
    }
    if (_act_3161)
    {
        float v3165 = max(v3164, v3164);
        float v3166 = saturate(v3165);
        float v3167 = max(v3163, v3163);
        float v3168 = saturate(v3167);
        float v3169 = max(v3162, v3162);
        float v3170 = saturate(v3169);
        float v3171 = (asfloat(0x41f80000u) * v3166);
        float v3172 = (asfloat(0x41f80000u) * v3168);
        float v3173 = (asfloat(0x427c0000u) * v3170);
        int v3174 = int(uint(v3171));
        int v3175 = int(uint(v3172));
        int v3176 = int(uint(v3173));
        int v3177 = int(uint(v3174) << (uint(6) & 31u));
        int v3178 = int(uint(v3175) << (uint(11) & 31u));
        int v3179 = int(uint(v3177) | uint(v3176));
        int v3180 = int(uint(v3179) | uint(v3178));
        float v3181 = asfloat(v3180);
        int v3182 = int(uint(v14) + uint(832));
        int v3183 = int(uint(v3182) >> (uint(5) & 31u));
        int v3184 = int(uint(v3183) << (uint(2) & 31u));
        int4 v3185 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3184)))), 0, 0, 0);
        int v3186 = v3185.x;
        int v3187 = int(uint(v3186) & uint(-805306369));
        int v3188 = int(min(uint(v3187), NULL_SLOT));
        RWTexture2D<float4> _h_72_3190 = ResourceDescriptorHeap[uint(v3188)];
        _h_72_3190[uint2(uint(v170), uint(v172))] = float4(v3181, v3181, v3181, v3181);
        int _phi_3191_3192 = v3176;
        int _phi_3191_3193 = v3178;
        v3192 = _phi_3191_3192;
        v3193 = _phi_3191_3193;
        _act_3191 = true;
    }
    if (_act_3191)
    {
        int _phi_3194_3195 = v3192;
        int _phi_3194_3196 = v3193;
        v3195 = _phi_3194_3195;
        v3196 = _phi_3194_3196;
        _act_3194 = true;
    }
    if (_act_3194)
    {
        bool v3197 = (v233 || v155);
        return;
    }
    if (_act_3198)
    {
        int v3199 = int(uint(v32) + uint(32));
        int4 v3200 = _sload4(asint(_h_0_35.Load4(uint(v3199))));
        int v3201 = v3200.w;
        bool v3202 = (v3201 == 0);
        if (v3202)
        {
            _act_3222 = true;
        }
        else
        {
            _act_3203 = true;
        }
    }
    if (_act_3203)
    {
        int v3204 = int(uint(v14) + uint(736));
        int v3205 = int(uint(v3204) >> (uint(5) & 31u));
        int v3206 = int(uint(v3205) << (uint(2) & 31u));
        int4 v3207 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3206)))), 0, 0, 0);
        int v3208 = v3207.x;
        int v3209 = int(uint(v3208) & uint(-805306369));
        int v3210 = int(min(uint(v3209), NULL_SLOT));
        RWTexture2D<float4> _h_76_3212 = ResourceDescriptorHeap[uint(v3210)];
        _h_76_3212[uint2(uint(v3195), uint(v3196))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        int v3213 = int(uint(v14) + uint(640));
        int v3214 = int(uint(v3213) >> (uint(5) & 31u));
        int v3215 = int(uint(v3214) << (uint(2) & 31u));
        int4 v3216 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3215)))), 0, 0, 0);
        int v3217 = v3216.x;
        int v3218 = int(uint(v3217) & uint(-805306369));
        int v3219 = int(min(uint(v3218), NULL_SLOT));
        RWTexture2D<float4> _h_76_3221 = ResourceDescriptorHeap[uint(v3219)];
        _h_76_3221[uint2(uint(v3195), uint(v3196))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        _act_3241 = true;
    }
    if (_act_3222)
    {
        int v3223 = int(uint(v14) + uint(704));
        int v3224 = int(uint(v3223) >> (uint(5) & 31u));
        int v3225 = int(uint(v3224) << (uint(2) & 31u));
        int4 v3226 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3225)))), 0, 0, 0);
        int v3227 = v3226.x;
        int v3228 = int(uint(v3227) & uint(-805306369));
        int v3229 = int(min(uint(v3228), NULL_SLOT));
        RWTexture2D<float4> _h_77_3231 = ResourceDescriptorHeap[uint(v3229)];
        _h_77_3231[uint2(uint(v3195), uint(v3196))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        int v3232 = int(uint(v14) + uint(672));
        int v3233 = int(uint(v3232) >> (uint(5) & 31u));
        int v3234 = int(uint(v3233) << (uint(2) & 31u));
        int4 v3235 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3234)))), 0, 0, 0);
        int v3236 = v3235.x;
        int v3237 = int(uint(v3236) & uint(-805306369));
        int v3238 = int(min(uint(v3237), NULL_SLOT));
        RWTexture2D<float4> _h_77_3240 = ResourceDescriptorHeap[uint(v3238)];
        _h_77_3240[uint2(uint(v3195), uint(v3196))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        _act_3241 = true;
    }
    if (_act_3241)
    {
        int v3242 = int(uint(v14) >> (uint(5) & 31u));
        int v3243 = int(uint(v3242) << (uint(2) & 31u));
        int4 v3244 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3243)))), 0, 0, 0);
        int v3245 = v3244.x;
        bool v3246 = (v3245 < 0);
        int v3247 = int(uint(v3245) & uint(268435455));
        int v3248 = (v3246 ? int(HEAP_VIEW_SLOT) : v3247);
        int v3249 = int(uint(v3245) << (uint(4) & 31u));
        int v3250 = int(min(uint(v3248), NULL_SLOT));
        int v3253 = int(uint(v3245) >> (uint(26) & 31u));
        int v3254 = int(uint(v3253) & uint(12));
        int v3255 = (v3246 ? v3249 : v3254);
        int v3256 = int(uint(56) + uint(v3255));
        ByteAddressBuffer _h_78_3252 = ResourceDescriptorHeap[uint(v3250)];
        int4 v3257 = int4(WaveReadLaneFirst(asint(_h_78_3252.Load(uint(v3256)))), 0, 0, 0);
        int v3258 = v3257.x;
        float v3259 = asfloat(v3258);
        int v3260 = int(uint(v14) + uint(512));
        int v3261 = int(uint(v3260) >> (uint(5) & 31u));
        int v3262 = int(uint(v3261) << (uint(2) & 31u));
        int4 v3263 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3262)))), 0, 0, 0);
        int v3264 = v3263.x;
        int v3265 = int(uint(v3264) & uint(-805306369));
        int v3266 = int(min(uint(v3265), NULL_SLOT));
        RWTexture2D<float4> _h_78_3268 = ResourceDescriptorHeap[uint(v3266)];
        _h_78_3268[uint2(uint(v3195), uint(v3196))] = float4(v3259, v3259, v3259, v3259);
        int v3269 = int(uint(v14) + uint(576));
        int v3270 = int(uint(v3269) >> (uint(5) & 31u));
        int v3271 = int(uint(v3270) << (uint(2) & 31u));
        int4 v3272 = int4(WaveReadLaneFirst(asint(_t252.Load(uint(v3271)))), 0, 0, 0);
        int v3273 = v3272.x;
        int v3274 = int(uint(v3273) & uint(-805306369));
        int v3275 = int(min(uint(v3274), NULL_SLOT));
        RWTexture2D<float4> _h_78_3277 = ResourceDescriptorHeap[uint(v3275)];
        _h_78_3277[uint2(uint(v3195), uint(v3196))] = float4(0.0f, 0.0f, 0.0f, 0.0f);
        _act_3278 = true;
    }
    if (_act_3278)
    {
    }
}

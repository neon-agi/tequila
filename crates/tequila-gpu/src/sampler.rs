//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilteringMode {
    Default,
    Aniso16,
    Aniso16Sharp,
}

fn filtering_mode() -> FilteringMode {
    static MODE: std::sync::OnceLock<FilteringMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        match std::env::var("TEQUILA_TEXTURE_FILTERING")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some(v) if v.eq_ignore_ascii_case("16x") => FilteringMode::Aniso16,
            Some(v) if v.eq_ignore_ascii_case("16x-sharp") => FilteringMode::Aniso16Sharp,
            _ => FilteringMode::Default,
        }
    })
}

fn adjusted_bias(first: f32, second: f32, mode: FilteringMode) -> f32 {
    if mode != FilteringMode::Aniso16Sharp {
        return first;
    }
    let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
    let sec = clean(second).clamp(-2.0, 31.0 / 16.0);
    let extra = if sec < 0.0 { sec } else { 0.0 };
    (clean(first) + extra).clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

impl Fields {
    fn host_with_mode(&self, mode: FilteringMode) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let point_1x = self.mag == 2 && self.min == 2 && self.anisotropy == 1;
        let aniso = !point_1x && (self.mag >= 2 || self.min >= 2);
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        let aniso16 = matches!(mode, FilteringMode::Aniso16 | FilteringMode::Aniso16Sharp);
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if !aniso {
                1
            } else if aniso16 && reduction == 0 {
                16
            } else {
                self.anisotropy.clamp(1, 16)
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    let mode = filtering_mode();
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: adjusted_bias(f(11), f(12), mode),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host_with_mode(mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_modes_preserve_default_and_upgrade_opt_in_af() {
        let base = Fields {
            mag: 3,
            min: 3,
            mip: 2,
            mode: 0,
            address: [1, 1, 1],
            anisotropy: 4,
            compare: 0,
            min_lod: 0.0,
            max_lod: 16.0,
            bias: 0.0,
            border: [0.0; 4],
        };
        assert_eq!(base.host_with_mode(FilteringMode::Default).MaxAnisotropy, 4);
        assert_eq!(base.host_with_mode(FilteringMode::Aniso16).MaxAnisotropy, 16);
        assert_eq!(base.host_with_mode(FilteringMode::Aniso16Sharp).MaxAnisotropy, 16);
        // Comparison samplers never get overridden.
        let cmp = Fields { compare: 4, ..base };
        assert_eq!(cmp.host_with_mode(FilteringMode::Aniso16).MaxAnisotropy, 4);
        // 16x-sharp deepens negative secondary mip bias only.
        assert_eq!(adjusted_bias(0.0, -0.5, FilteringMode::Default), 0.0);
        assert_eq!(adjusted_bias(0.0, -0.5, FilteringMode::Aniso16Sharp), -0.5);
        assert_eq!(adjusted_bias(0.0, 0.5, FilteringMode::Aniso16Sharp), 0.0);
    }
}

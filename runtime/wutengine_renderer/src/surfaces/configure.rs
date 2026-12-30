use wgpu::CompositeAlphaMode;
use wgpu::DownlevelFlags;
use wgpu::PresentMode;
use wgpu::SurfaceColorSpace;
use wgpu::SurfaceColorSpaces;
use wgpu::SurfaceConfiguration;
use wgpu::SurfaceFormatCapabilities;
use wgpu::TextureFormat;
use wgpu::TextureUsages;

use crate::adapter;
use crate::device;
use crate::log;
use crate::surfaces::SurfaceData;
use crate::surfaces::SurfaceId;

/// The vsync setting for the main surface
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VsyncSetting {
    /// Vsync on: [`PresentMode::Fifo`]
    On,

    /// [`PresentMode::Mailbox`] if supported, [`PresentMode::Fifo`] otherwise
    Fast,
    /// [`PresentMode::FifoRelaxed`] if supported, [`PresentMode::Fifo`] otherwise
    Adaptive,

    /// First supported out of [`PresentMode::Immediate`], [`PresentMode::Mailbox`] and
    /// [`PresentMode::Fifo`]
    Off,
}

/// The type of the surface. The main surface is used for pacing the entire game,
/// so has more options to control it. Other `surface_ids` always choose the best supported
/// mode that follows the main surface
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceType {
    /// The main surface
    Main,

    /// Any other surface
    Other,
}

/// Placeholder for later when we might support HDR
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrMode {
    /// Standard dynamic range
    Sdr,
}

/// Reconfigures the surface for the given `surface_id`
pub(super) fn configure(surface_id: SurfaceId, surface: &mut SurfaceData) {
    profiling::function_scope!();

    let capabilities = surface.native_surface.get_capabilities(adapter());

    let (format, color_space) = get_best_format(&capabilities.format_capabilities, HdrMode::Sdr);
    let present_mode = get_best_present_mode(
        &capabilities.present_modes,
        surface.surface_type,
        VsyncSetting::On,
    );

    // Only an sRGB surface needs an extra view format: its non-sRGB variant, if the adapter allows surface view
    // formats. Otherwise the view uses the configured format itself
    let view_formats = if format.has_srgb_suffix()
        && adapter()
            .get_downlevel_capabilities()
            .flags
            .contains(DownlevelFlags::SURFACE_VIEW_FORMATS)
    {
        vec![format.remove_srgb_suffix()]
    } else {
        Vec::new()
    };

    let desired_maximum_frame_latency = if surface.surface_type == SurfaceType::Main {
        2
    } else {
        // Non-main surfaces always get 3, as they prefer `Mailbox` as the present mode.
        // `Mailbox` only runs at unlimited framerates if this setting is 3, so this
        // must be the fixed value if we want the main surface to control the pace.
        3
    };

    let surface_configuration = SurfaceConfiguration {
        usage: TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space,
        width: surface.size.0,
        height: surface.size.1,
        present_mode,
        desired_maximum_frame_latency,
        alpha_mode: CompositeAlphaMode::Opaque,
        view_formats,
    };

    log::debug!("Configuring surface for surface_id {surface_id} to: {surface_configuration:#?}");

    surface
        .native_surface
        .configure(device(), &surface_configuration);

    surface.configured = true;
}

/// Given an ordered list of supported formats (most prefered first),
/// returns the first format that matches the given color space preference.
/// If `hdr` is not [`HdrMode::Sdr`], tries to find an HDR format. If that's not possible,
/// returns an SDR format instead.
fn get_best_format(
    supported_formats: &[SurfaceFormatCapabilities],
    hdr: HdrMode,
) -> (TextureFormat, SurfaceColorSpace) {
    assert!(
        !supported_formats.is_empty(),
        "Must be given at least one format"
    );

    if hdr == HdrMode::Sdr {
        return (
            get_best_sdr_format(supported_formats).expect("Should find at least one SDR format"),
            SurfaceColorSpace::Srgb,
        );
    }

    panic!("HDR Output is not yet implemented")
}

/// Returns the most preferred format with the sRGB color space, preferring formats without an sRGB suffix since
/// output encoding happens in the renderer. Only falls back to an sRGB format if the surface offers nothing else
fn get_best_sdr_format(supported_formats: &[SurfaceFormatCapabilities]) -> Option<TextureFormat> {
    // First we find all non-HDR color spaces
    let srgb_color_space_formats = supported_formats
        .iter()
        .filter(|format_capability| {
            format_capability
                .color_spaces
                .contains(SurfaceColorSpaces::SRGB)
        })
        .map(|format_capability| format_capability.format)
        .collect::<Vec<_>>();

    // Then, for those color spaces, we try to find one that has a non-sRGB-encoding
    // texture format
    for color_space_format in &srgb_color_space_formats {
        if !color_space_format.has_srgb_suffix() {
            return Some(*color_space_format);
        }
    }

    // If we can't find one, we simply pick the first supported one
    srgb_color_space_formats.first().copied()
}

fn get_best_present_mode(
    supported_modes: &[PresentMode],
    surface_type: SurfaceType,
    vsync: VsyncSetting,
) -> PresentMode {
    match surface_type {
        SurfaceType::Main => match vsync {
            VsyncSetting::On => PresentMode::Fifo,
            VsyncSetting::Fast => first_supported_out_of(supported_modes, &[PresentMode::Mailbox]),
            VsyncSetting::Adaptive => {
                first_supported_out_of(supported_modes, &[PresentMode::FifoRelaxed])
            }
            VsyncSetting::Off => first_supported_out_of(
                supported_modes,
                &[PresentMode::Immediate, PresentMode::Mailbox],
            ),
        },
        SurfaceType::Other => first_supported_out_of(
            supported_modes,
            &[PresentMode::Mailbox, PresentMode::Immediate],
        ),
    }
}

fn first_supported_out_of(supported_modes: &[PresentMode], to_try: &[PresentMode]) -> PresentMode {
    for present_mode in to_try {
        if supported_modes.contains(present_mode) {
            return *present_mode;
        }
    }

    // Fallback is always FIFO, since that's the only mode always supported everywhere
    PresentMode::Fifo
}

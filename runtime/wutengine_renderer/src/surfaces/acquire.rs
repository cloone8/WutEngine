use wgpu::CurrentSurfaceTexture;
use wgpu::SurfaceTexture;
use wgpu::TextureFormat;
use wgpu::TextureView;
use wgpu::TextureViewDescriptor;

use crate::log;
use crate::queue;
use crate::surfaces;
use crate::surfaces::SurfaceData;
use crate::surfaces::SurfaceId;
use crate::surfaces::surfaces;

/// An acquired rendering surface
#[derive(Debug)]
pub(crate) struct AcquiredSurface {
    /// The ID of the surface
    pub(crate) id: SurfaceId,

    /// The actual surface texture
    pub(crate) texture: SurfaceTexture,

    /// The view into the surface texture
    pub(crate) view: TextureView,

    /// The format of [`Self::view`]
    pub(crate) view_format: TextureFormat,
}

impl AcquiredSurface {
    /// Presents this surface texture
    pub(crate) fn present(self) {
        profiling::function_scope!();

        let surfaces = surfaces().read();

        let surface_data = surfaces.get(&self.id).expect("Missing surface");

        if let Some(pre_present) = surface_data.pre_present_callback.as_ref() {
            pre_present();
        }

        queue().present(self.texture);
    }
}

/// Attempts to acquire all known surfaces. If any surfaces are not yet configured,
/// this function does so. Stores an [`AcquiredSurface`] to each surface that was successfully
/// acquired. Note that this does not mean that _all_ surfaces were acquired.
///
/// Calling this function repeatedly is safe. Already acquired surfaces are skipped.
///
/// To obtain the acquired surfaces, see [`take_acquired_surfaces`]
pub(crate) fn acquire_surfaces() {
    profiling::function_scope!();

    let mut surfaces = surfaces().write();

    for (surface, data) in surfaces.iter_mut() {
        if data.acquired_surface.is_some() {
            // Surface already acquired, skip
            continue;
        }

        if data.size.0 == 0 || data.size.1 == 0 {
            // Zero sized surfaces are not valid render targets
            continue;
        }

        if !data.configured {
            surfaces::configure(*surface, data);
        }

        let Some(surface_texture) = acquire_surface_texture_for_surface(*surface, data) else {
            // We're unable to acquire the surface texture for whatever reason
            continue;
        };

        let view_descriptor = TextureViewDescriptor::default();

        data.acquired_surface = Some(AcquiredSurface {
            id: *surface,
            view: surface_texture.texture.create_view(&view_descriptor),
            view_format: view_descriptor
                .format
                .unwrap_or(surface_texture.texture.format()), // `None` picks the format of the texture itself
            texture: surface_texture,
        });
    }
}

/// Returns the data for the acquired surfaces. Surfaces that exist but have not been acquired
/// through a call to [`acquire_surfaces`] (or were not acquired successfully) are not returned.
///
/// Any surfaces returned by this function are marked unacquired, and will need to be acquired
/// again.
pub(crate) fn take_acquired_surfaces() -> Vec<AcquiredSurface> {
    profiling::function_scope!();

    let mut surfaces = surfaces().write();

    surfaces
        .values_mut()
        .filter_map(|surface_data| surface_data.acquired_surface.take())
        .collect()
}

fn acquire_surface_texture_for_surface(
    surface_id: SurfaceId,
    surface_data: &mut SurfaceData,
) -> Option<SurfaceTexture> {
    profiling::function_scope!();

    match surface_data.native_surface.get_current_texture() {
        CurrentSurfaceTexture::Success(surface_texture) => Some(surface_texture),
        CurrentSurfaceTexture::Suboptimal(surface_texture) => {
            // Make sure we reconfigure the next time we acquire surfaces
            surface_data.configured = false;
            Some(surface_texture)
        }
        CurrentSurfaceTexture::Timeout => {
            log::warn!("Skipping rendering to surface {surface_id} due to timeout");
            None
        }
        CurrentSurfaceTexture::Occluded => None,
        CurrentSurfaceTexture::Outdated => {
            surface_data.configured = false;
            None
        }
        CurrentSurfaceTexture::Lost => {
            surface_data.configured = false;
            None
        }
        CurrentSurfaceTexture::Validation => {
            log::error!("Validation error when acquiring surface {surface_id}");
            None
        }
    }
}

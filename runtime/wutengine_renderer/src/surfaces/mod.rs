//! Rendering surface management

use std::collections::HashMap;
use std::sync::OnceLock;

use wgpu::Surface;
use wgpu::SurfaceTarget;
use wutengine_macro::unique_id_type32;
use wutengine_math::color::Color;
use wutengine_sync::RwLock;
use wutengine_sync::thread_context;

use crate::instance;
use crate::log;

mod configure;
pub use configure::*;

mod acquire;
pub(crate) use acquire::*;

unique_id_type32! {
    /// Identifier for a single surface
    pub SurfaceId
}

static SURFACES: OnceLock<RwLock<HashMap<SurfaceId, SurfaceData>>> = OnceLock::new();

type PrePresentFn = dyn Fn() + Send + Sync;

#[derive(derive_more::Debug)]
struct SurfaceData {
    /// NOTE: Must be declared before [`Self::native_surface`] so that this is dropped _before_
    /// [`Self::native_surface`].
    acquired_surface: Option<AcquiredSurface>,
    native_surface: Surface<'static>,
    configured: bool,
    surface_type: SurfaceType,
    size: (u32, u32),
    clear_color: Color,

    #[debug(skip)]
    pre_present_callback: Option<Box<PrePresentFn>>,
}

impl SurfaceData {
    fn new(
        native_surface: Surface<'static>,
        surface_type: SurfaceType,
        size: (u32, u32),
        clear_color: Color,
        pre_present_callback: Option<Box<PrePresentFn>>,
    ) -> Self {
        Self {
            native_surface,
            surface_type,
            size,
            clear_color,
            pre_present_callback,
            acquired_surface: None,
            configured: false,
        }
    }
}

fn surfaces() -> &'static RwLock<HashMap<SurfaceId, SurfaceData>> {
    SURFACES.get().expect("Surfaces not yet initialized")
}

/// Initializes the surfaces map. Should just be called once
pub(super) fn init_surface_map() {
    SURFACES
        .set(RwLock::new(HashMap::new()))
        .expect("Surface map already initialized");
}

/// Initializes the rendering surface for the given native `surface_id`, with the given handle
pub fn initialize(
    surface_type: SurfaceType,
    surface_size: (u32, u32),
    surface_clear_color: Color,
    native: impl Into<SurfaceTarget<'static>>,
    pre_present_callback: Option<Box<PrePresentFn>>,
) -> SurfaceId {
    profiling::function_scope!();
    thread_context::assert_main_context();

    let surface_id = SurfaceId::new();

    let surface = instance()
        .create_surface(native)
        .expect("Failed to initialize surface for surface_id"); //TODO: Handle properly

    surfaces().write().insert(
        surface_id,
        SurfaceData::new(
            surface,
            surface_type,
            surface_size,
            surface_clear_color,
            pre_present_callback,
        ),
    );

    surface_id
}

/// Removes the rendering surface for the given `surface_id`
pub fn remove(surface_id: SurfaceId) {
    profiling::function_scope!();
    thread_context::assert_main_context();

    let surface = surfaces().write().remove(&surface_id);

    if surface.is_none() {
        log::error!("Failed to remove surface for unknown surface_id {surface_id}");
    }
}

/// Runs the callback with the [`Surface`] for the given `surface_id`
pub fn get<T>(surface_id: SurfaceId, cb: impl FnOnce(&Surface<'static>) -> T) -> T {
    profiling::function_scope!();

    let surfaces = surfaces().read();

    let surface = surfaces
        .get(&surface_id)
        .expect("Missing surface for surface_id");

    cb(&surface.native_surface)
}

/// Updates the size of the given surface. The size is the physical size (in pixels)
pub fn change_surface_size(surface_id: SurfaceId, size: (u32, u32)) {
    profiling::function_scope!();
    log::trace!(
        "Updating size for surface {surface_id} to {}x{}",
        size.0,
        size.1
    );

    let mut surfaces = surfaces().write();

    let Some(surface) = surfaces.get_mut(&surface_id) else {
        log::error!("Cannot find surface for surface_id {surface_id}");
        return;
    };

    surface.size = size;
    surface.acquired_surface = None; // Resize invalidates any previously acquired image
    surface.configured = false;
}

/// Updates the clear color of the given surface
pub fn change_surface_clear_color(surface_id: SurfaceId, clear_color: Color) {
    profiling::function_scope!();

    let mut surfaces = surfaces().write();

    let Some(surface) = surfaces.get_mut(&surface_id) else {
        log::error!("Cannot find surface for surface_id {surface_id}");
        return;
    };

    surface.clear_color = clear_color;
}

/// Returns the configured clear color for the given surface
pub(crate) fn get_clear_color(surface_id: SurfaceId) -> Option<Color> {
    profiling::function_scope!();

    let surfaces = surfaces().read();

    let Some(surface) = surfaces.get(&surface_id) else {
        log::error!("Cannot find surface for surface_id {surface_id}");
        return None;
    };

    Some(surface.clear_color)
}

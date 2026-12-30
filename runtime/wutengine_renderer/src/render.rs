//! Main in-frame render functions

use wgpu::CommandEncoder;
use wgpu::CommandEncoderDescriptor;
use wgpu::LoadOp;
use wgpu::Operations;
use wgpu::RenderPassColorAttachment;
use wgpu::RenderPassDescriptor;
use wgpu::StoreOp;
use wutengine_sync::thread_context;

use crate::array_to_wgpu_color;
use crate::device;
use crate::label;
use crate::queue;
use crate::surfaces;
use crate::surfaces::AcquiredSurface;

/// Renders the current state of the renderer
pub fn render() {
    profiling::function_scope!();
    thread_context::assert_main_context();

    // Usually this does nothing due to the call to the same function
    // at the end of the render loop, but this acquires any dropped images due to resizes
    // or on the first frame
    surfaces::acquire_surfaces();

    let surfaces = surfaces::take_acquired_surfaces();

    if surfaces.is_empty() {
        // Nothing to render to
        return;
    }

    let mut command_encoder = device().create_command_encoder(&CommandEncoderDescriptor {
        label: label!("WutEngine command encoder"),
    });

    record(&mut command_encoder, &surfaces);

    queue().submit([command_encoder.finish()]);

    for surface in surfaces {
        surface.present();
    }

    // Doing this at the end of the render loop makes sure we wait for vsync before
    // all input events arrive, giving us fresher input the next frame. Web does not
    // support holding on to the surface image between frames due to the way the browser
    // handles the canvas.
    if !cfg!(target_arch = "wasm32") {
        surfaces::acquire_surfaces();
    }
}

fn record(encoder: &mut CommandEncoder, surfaces: &[AcquiredSurface]) {
    profiling::function_scope!();

    for surface in surfaces {
        let _ = encoder.begin_render_pass(&RenderPassDescriptor {
            label: label!("Surface {} clear pass", surface.id),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &surface.view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(get_clear_color(surface)),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
}

fn get_clear_color(surface: &AcquiredSurface) -> wgpu::Color {
    let clear_color = surfaces::get_clear_color(surface.id).expect("Missing surface");

    let needs_srgb_encode = !surface.view_format.has_srgb_suffix();

    let color_array = if needs_srgb_encode {
        clear_color.to_srgb()
    } else {
        clear_color.as_array()
    };

    array_to_wgpu_color(color_array)
}

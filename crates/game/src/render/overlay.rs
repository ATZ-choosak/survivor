//! Draws the menus and the HUD over the finished frame.

use egui_wgpu::{RendererOptions, ScreenDescriptor};

/// What `egui` wants on screen in one frame. Its texture changes must be taken out by
/// [`Overlay`] before it is dropped, or `egui` panics in debug builds.
#[derive(Default)]
pub struct UiFrame {
    pub shapes: Vec<egui::ClippedPrimitive>,
    pub textures: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

pub struct Overlay {
    renderer: egui_wgpu::Renderer,
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let options = RendererOptions::default();
        Self {
            renderer: egui_wgpu::Renderer::new(device, format, options),
        }
    }

    /// Applies texture changes. They are only sent once, so call this even for a frame that is
    /// skipped.
    pub fn update_textures(&mut self, gpu: &super::Gpu, frame: &mut UiFrame) {
        for (id, deltas) in frame.textures.set.drain() {
            for delta in &deltas {
                self.renderer
                    .update_texture(&gpu.device, &gpu.queue, id, delta);
            }
        }
    }

    /// Call after the frame that used them was submitted or skipped.
    pub fn free_textures(&mut self, frame: &mut UiFrame) {
        for id in frame.textures.free.drain() {
            self.renderer.free_texture(&id);
        }
    }

    /// Uploads the shapes; call before starting the pass for [`Self::draw`].
    pub fn prepare(
        &mut self,
        gpu: &super::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        frame: &UiFrame,
        size: [u32; 2],
    ) {
        // Only paint callbacks return command buffers, and there are none.
        let callbacks = self.renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            encoder,
            &frame.shapes,
            &screen(frame, size),
        );
        debug_assert!(callbacks.is_empty());
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'static>, frame: &UiFrame, size: [u32; 2]) {
        self.renderer
            .render(pass, &frame.shapes, &screen(frame, size));
    }
}

fn screen(frame: &UiFrame, size: [u32; 2]) -> ScreenDescriptor {
    ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: frame.pixels_per_point,
    }
}

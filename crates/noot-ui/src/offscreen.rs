//! Draws frames with no window, into memory: for pictures of a screen and for timing.

use crate::theme;
use egui::{Context, RawInput, Rect, Ui, vec2};
use egui_wgpu::wgpu;
use egui_wgpu::{RenderState, RendererOptions, ScreenDescriptor, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use std::time::{Duration, Instant};

pub struct Offscreen {
    ctx: Context,
    state: RenderState,
    target: wgpu::Texture,
    size: [u32; 2],
    frames: u32,
    /// What the mouse does in the next frame: for a picture of what pointing at something
    /// shows, or a click on it.
    pub events: Vec<egui::Event>,
}

/// The graphics set-up that every screen uses: the low-power adapter where there is a choice.
pub fn graphics(setup: WgpuSetupCreateNew) -> WgpuConfiguration {
    let setup = WgpuSetupCreateNew { power_preference: wgpu::PowerPreference::LowPower, ..setup };
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(setup), ..Default::default() }
}

impl Offscreen {
    /// A screen of `size` pixels at 100% scale.
    pub fn new(size: [u32; 2]) -> Result<Self, String> {
        let config = graphics(WgpuSetupCreateNew::without_display_handle());
        let instance = pollster::block_on(config.wgpu_setup.new_instance());
        let state = pollster::block_on(RenderState::create(&config, &instance, None, RendererOptions::default()))
            .map_err(|e| e.to_string())?;
        let target = state.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        Ok(Self { ctx, state, target, size, frames: 0, events: Vec::new() })
    }

    /// The name of the graphics adapter that draws.
    pub fn adapter(&self) -> String {
        let info = self.state.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
    }

    /// Draws one frame and waits for the graphics card to finish it. Returns how long that took.
    pub fn frame(&mut self, mut draw: impl FnMut(&mut Ui)) -> Duration {
        let start = Instant::now();
        // At a bigger size of the whole program, the same pixels are fewer points.
        let points = vec2(self.size[0] as f32, self.size[1] as f32) / self.ctx.zoom_factor();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, points)),
            time: Some(self.frames as f64 / 60.0),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        self.frames += 1;
        let mut output = self.ctx.run_ui(input, |ui| draw(ui));
        let shapes = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let screen = ScreenDescriptor { size_in_pixels: self.size, pixels_per_point: output.pixels_per_point };

        let (device, queue) = (&self.state.device, &self.state.queue);
        let mut renderer = self.state.renderer.write();
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(device, queue, *id, delta);
            }
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        renderer.update_buffers(device, queue, &mut encoder, &shapes, &screen);
        let view = self.target.create_view(&Default::default());
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), &shapes, &screen);
        queue.submit([encoder.finish()]);
        for id in &output.textures_delta.free {
            renderer.free_texture(id);
        }
        output.textures_delta.clear();
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        start.elapsed()
    }

    /// The last frame, as rows of red, green, blue and alpha bytes.
    pub fn pixels(&self) -> Vec<u8> {
        let [width, height] = self.size;
        // The graphics card wants each row to start on a multiple of 256 bytes.
        let row = (width * 4).next_multiple_of(256);
        let (device, queue) = (&self.state.device, &self.state.queue);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            self.target.size(),
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        let mapped = buffer.slice(..).get_mapped_range().expect("the frame was copied into the buffer");
        mapped.chunks(row as usize).flat_map(|r| &r[..width as usize * 4]).copied().collect()
    }
}

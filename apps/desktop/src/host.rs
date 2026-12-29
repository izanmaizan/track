use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result};
use egui::ViewportId;
use egui_wgpu::{
    RendererOptions, SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew,
    WgpuSetupExisting, wgpu, winit::Painter,
};
use egui_winit::winit::{
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes},
};

pub struct Gpu(WgpuSetupExisting);

impl Gpu {
    pub fn new(event_loop: &ActiveEventLoop) -> Result<Self> {
        let display = event_loop.owned_display_handle();
        pollster::block_on(async {
            let setup = WgpuSetupCreateNew::from_display_handle(display);
            let mut descriptor = setup.instance_descriptor;
            descriptor.display = setup.display_handle.map(|d| d.clone_for_wgpu());
            descriptor.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
            let instance = wgpu::Instance::new(descriptor);
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    ..Default::default()
                })
                .await
                .context("no usable GPU")?;
            let (device, queue) = adapter
                .request_device(&(setup.device_descriptor)(&adapter))
                .await
                .context("the GPU refused to open")?;
            Ok(Self(WgpuSetupExisting { instance, adapter, device, queue }))
        })
    }

    fn for_window(&self) -> Result<WgpuSetupExisting> {
        let mut setup = self.0.clone();
        if cfg!(windows) {
            let descriptor = WgpuSetupCreateNew::without_display_handle().device_descriptor;
            (setup.device, setup.queue) =
                pollster::block_on(setup.adapter.request_device(&descriptor(&setup.adapter)))
                    .context("the GPU refused to open")?;
        }
        Ok(setup)
    }
}

pub struct Host {
    pub window: Arc<Window>,
    pub ctx: egui::Context,
    pub focused: bool,
    pub repaint_at: Option<Instant>,
    state: egui_winit::State,
    painter: Painter,
}

impl Host {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        attributes: WindowAttributes,
    ) -> Result<Self> {
        let transparent = attributes.transparent();
        let window = Arc::new(event_loop.create_window(attributes.with_visible(false))?);
        let ctx = egui::Context::default();
        crate::ui::install_style(&ctx);
        let config = WgpuConfiguration {
            wgpu_setup: WgpuSetup::Existing(gpu.for_window()?),
            surface: SurfaceConfig {
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: Some(1),
            },
            ..WgpuConfiguration::default()
        };
        let options = RendererOptions { msaa_samples: 4, ..RendererOptions::default() };
        let mut painter =
            pollster::block_on(Painter::new(ctx.clone(), config, transparent, options));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone())))
            .context("could not draw to the window")?;
        let state = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            painter.max_texture_side(),
        );
        Ok(Self { window, ctx, focused: false, repaint_at: None, state, painter })
    }

    pub fn on_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }
            WindowEvent::Focused(focused) => self.focused = *focused,
            WindowEvent::RedrawRequested => return,
            _ => {}
        }
        if self.state.on_window_event(&self.window, event).repaint {
            self.window.request_redraw();
        }
    }

    pub fn paint(&mut self, clear: egui::Color32, ui: impl FnMut(&mut egui::Ui)) {
        self.repaint_at = None;
        let input = self.state.take_egui_input(&self.window);
        let mut output = self.ctx.run_ui(input, ui);
        self.state.handle_platform_output(&self.window, output.platform_output);
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            clear.to_normalized_gamma_f32(),
            &primitives,
            &mut output.textures_delta,
            Vec::new(),
            &self.window,
        );
        if let Some(viewport) = output.viewport_output.get(&ViewportId::ROOT) {
            if viewport.repaint_delay.is_zero() {
                self.window.request_redraw();
            } else if viewport.repaint_delay < Duration::from_secs(3600) {
                self.repaint_at = Some(Instant::now() + viewport.repaint_delay);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_system_has_a_way_to_draw() {
        assert!(!wgpu::Instance::enabled_backend_features().is_empty());
    }
}

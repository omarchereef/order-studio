//! An AnyRender WindowRenderer for rendering pixel buffers using the softbuffer crate

#![cfg_attr(docsrs, feature(doc_cfg))]

use anyrender::{ImageRenderer, RenderContext, Scene, WindowHandle, WindowRenderer};

pub mod damage;
use softbuffer::{Context, Surface};
use std::{num::NonZero, sync::Arc};

/// Configuration options for the Softbuffer renderer.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SoftbufferRendererOptions {
    /// Background color used to clear the frame.
    pub base_color: peniko::Color,
}

impl Default for SoftbufferRendererOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftbufferRendererOptions {
    pub const fn new() -> Self {
        Self {
            base_color: peniko::Color::WHITE,
        }
    }

    pub const fn base_color(self, base_color: peniko::Color) -> Self {
        Self { base_color, ..self }
    }
}

impl From<anyrender::RendererConfig> for SoftbufferRendererOptions {
    fn from(config: anyrender::RendererConfig) -> Self {
        let mut options = Self::default();
        if let Some(color) = config.base_color {
            options.base_color = color;
        }
        // `composite_alpha_mode` is intentionally ignored: softbuffer does not
        // support transparency, so any requested alpha mode degrades to opaque.
        options
    }
}

// Simple struct to hold the state of the renderer
pub struct ActiveRenderState {
    _context: Context<Arc<dyn WindowHandle>>,
    surface: Surface<Arc<dyn WindowHandle>, Arc<dyn WindowHandle>>,
}

#[allow(clippy::large_enum_variant)]
pub enum RenderState {
    Active(ActiveRenderState),
    Suspended,
}

pub struct SoftbufferWindowRenderer<Renderer: ImageRenderer> {
    // The fields MUST be in this order, so that the surface is dropped before the window
    // Window is cached even when suspended so that it can be reused when the app is resumed after being suspended
    render_state: RenderState,
    window_handle: Option<Arc<dyn WindowHandle>>,
    renderer: Renderer,
    painter: damage::Painter,
    config: SoftbufferRendererOptions,
    width: u32,
    height: u32,
    shown: Option<std::time::Instant>,
}

impl<Renderer: ImageRenderer> SoftbufferWindowRenderer<Renderer> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self::with_renderer(Renderer::new(0, 0))
    }

    pub fn with_renderer<R: ImageRenderer>(renderer: R) -> SoftbufferWindowRenderer<R> {
        SoftbufferWindowRenderer {
            render_state: RenderState::Suspended,
            window_handle: None,
            renderer,
            painter: Default::default(),
            config: SoftbufferRendererOptions::default(),
            width: 0,
            height: 0,
            shown: None,
        }
    }

    pub fn with_options(config: impl Into<SoftbufferRendererOptions>) -> Self {
        Self {
            render_state: RenderState::Suspended,
            window_handle: None,
            renderer: Renderer::new(0, 0),
            painter: Default::default(),
            config: config.into(),
            width: 0,
            height: 0,
            shown: None,
        }
    }

    pub fn try_with_options<E: std::error::Error>(
        config: impl TryInto<SoftbufferRendererOptions, Error = E>,
    ) -> Result<Self, E> {
        Ok(Self {
            render_state: RenderState::Suspended,
            window_handle: None,
            renderer: Renderer::new(0, 0),
            painter: Default::default(),
            config: config.try_into()?,
            width: 0,
            height: 0,
            shown: None,
        })
    }

    pub fn with_options_and_renderer<R: ImageRenderer>(
        renderer: R,
        config: impl TryInto<SoftbufferRendererOptions, Error = impl std::error::Error>,
    ) -> SoftbufferWindowRenderer<R> {
        SoftbufferWindowRenderer {
            render_state: RenderState::Suspended,
            window_handle: None,
            renderer,
            painter: Default::default(),
            config: config
                .try_into()
                .expect("Invalid Softbuffer renderer configuration"),
            width: 0,
            height: 0,
            shown: None,
        }
    }
}

impl<Renderer: ImageRenderer> RenderContext for SoftbufferWindowRenderer<Renderer> {
    fn try_register_custom_resource(
        &mut self,
        resource: Box<dyn std::any::Any>,
    ) -> Result<anyrender::ResourceId, anyrender::RegisterResourceError> {
        self.renderer.try_register_custom_resource(resource)
    }

    fn unregister_resource(&mut self, resource_id: anyrender::ResourceId) {
        self.renderer.unregister_resource(resource_id);
    }
}
impl<Renderer: ImageRenderer> WindowRenderer for SoftbufferWindowRenderer<Renderer> {
    type ScenePainter<'a>
        = Scene
    where
        Self: 'a;

    fn is_active(&self) -> bool {
        matches!(self.render_state, RenderState::Active(_))
    }

    fn resume<F: FnOnce() + 'static>(
        &mut self,
        window_handle: Arc<dyn WindowHandle>,
        width: u32,
        height: u32,
        on_ready: F,
    ) {
        let context = Context::new(window_handle.clone()).unwrap();
        let surface = Surface::new(&context, window_handle.clone()).unwrap();
        self.render_state = RenderState::Active(ActiveRenderState {
            _context: context,
            surface,
        });
        self.window_handle = Some(window_handle);

        self.set_size(width, height);
        on_ready();
    }

    fn complete_resume(&mut self) -> bool {
        true
    }

    fn suspend(&mut self) {
        self.render_state = RenderState::Suspended;
    }

    fn set_size(&mut self, physical_width: u32, physical_height: u32) {
        self.width = physical_width;
        self.height = physical_height;
        if let RenderState::Active(state) = &mut self.render_state {
            state
                .surface
                .resize(
                    NonZero::new(physical_width.max(1)).unwrap(),
                    NonZero::new(physical_height.max(1)).unwrap(),
                )
                .unwrap();
            self.painter.reset();
        };
    }

    // Order Studio: only what changed is drawn, see `damage`
    fn render<F: FnOnce(&mut Scene)>(&mut self, draw_fn: F) {
        let RenderState::Active(state) = &mut self.render_state else {
            return;
        };
        let mut scene = Scene::new();
        draw_fn(&mut scene);
        let Ok(mut surface_buffer) = state.surface.buffer_mut() else {
            return;
        };
        // the buffer does not hold the frame before: draw everything
        if surface_buffer.age() != 1 {
            self.painter.reset();
        }
        let changed = self.painter.draw(&mut self.renderer, scene, self.config.base_color, &mut surface_buffer, self.width.max(1), self.height.max(1));
        let changed = rects(&changed);
        if changed.is_empty() {
            drop(surface_buffer);
        } else {
            let _ = surface_buffer.present_with_damage(&changed);
        }
        pace(&mut self.shown);
    }
}

fn rects(areas: &[damage::Area]) -> Vec<softbuffer::Rect> {
    let rect = |a: &damage::Area| Some(softbuffer::Rect { x: a.x0 as u32, y: a.y0 as u32, width: NonZero::new((a.x1 - a.x0) as u32)?, height: NonZero::new((a.y1 - a.y0) as u32)? });
    areas.iter().filter_map(rect).collect()
}

/// Wait until the screen shows the frame, so that animations go at the pace of the screen.
fn pace(shown: &mut Option<std::time::Instant>) {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmFlush() -> i32;
        }
        // SAFETY: takes nothing and only waits
        if unsafe { DwmFlush() } == 0 {
            return;
        }
    }
    const FRAME: std::time::Duration = std::time::Duration::from_micros(8_000);
    if let Some(left) = shown.and_then(|t| FRAME.checked_sub(t.elapsed())) {
        std::thread::sleep(left);
    }
    *shown = Some(std::time::Instant::now());
}

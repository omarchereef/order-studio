//! An AnyRender WindowRenderer for rendering pixel buffers using the softbuffer crate

#![cfg_attr(docsrs, feature(doc_cfg))]

use anyrender::{ImageRenderer, RenderContext, Scene, WindowHandle, WindowRenderer};

pub mod damage;
use softbuffer::{Context, Surface};
use std::num::NonZero;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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

/// Order Studio: what draws. It is given back when nothing was drawn for a while, because it keeps a lot of memory.
struct Tools<Renderer> {
    renderer: Renderer,
    painter: damage::Painter,
    drawn: Instant,
    watched: bool,
}

const REST: Duration = Duration::from_millis(1500);

fn tools<R>(renderer: R) -> Arc<Mutex<Tools<R>>> {
    Arc::new(Mutex::new(Tools { renderer, painter: Default::default(), drawn: Instant::now(), watched: false }))
}

fn lock<R>(tools: &Mutex<Tools<R>>) -> MutexGuard<'_, Tools<R>> {
    tools.lock().unwrap_or_else(|e| e.into_inner())
}

/// Wait until nothing is drawn any more, and give the memory back.
fn watch<R: ImageRenderer + Send + 'static>(tools: Arc<Mutex<Tools<R>>>) {
    std::thread::spawn(move || {
        let mut left = REST;
        loop {
            std::thread::sleep(left);
            let mut t = lock(&tools);
            left = REST.saturating_sub(t.drawn.elapsed());
            if left.is_zero() {
                t.renderer = R::new(1, 1);
                t.painter.rest();
                t.watched = false;
                break;
            }
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetProcessHeap() -> *mut std::ffi::c_void;
                fn HeapCompact(heap: *mut std::ffi::c_void, flags: u32) -> usize;
            }
            // SAFETY: the heap of the process always exists, and may be compacted at any time
            unsafe { HeapCompact(GetProcessHeap(), 0) };
        }
    });
}

pub struct SoftbufferWindowRenderer<Renderer: ImageRenderer + Send + 'static> {
    // The fields MUST be in this order, so that the surface is dropped before the window
    // Window is cached even when suspended so that it can be reused when the app is resumed after being suspended
    render_state: RenderState,
    window_handle: Option<Arc<dyn WindowHandle>>,
    tools: Arc<Mutex<Tools<Renderer>>>,
    config: SoftbufferRendererOptions,
    width: u32,
    height: u32,
    shown: Option<Instant>,
}

impl<Renderer: ImageRenderer + Send + 'static> SoftbufferWindowRenderer<Renderer> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self::with_renderer(Renderer::new(0, 0))
    }

    pub fn with_renderer<R: ImageRenderer + Send + 'static>(renderer: R) -> SoftbufferWindowRenderer<R> {
        SoftbufferWindowRenderer {
            render_state: RenderState::Suspended,
            window_handle: None,
            tools: tools(renderer),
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
            tools: tools(Renderer::new(0, 0)),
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
            tools: tools(Renderer::new(0, 0)),
            config: config.try_into()?,
            width: 0,
            height: 0,
            shown: None,
        })
    }

    pub fn with_options_and_renderer<R: ImageRenderer + Send + 'static>(
        renderer: R,
        config: impl TryInto<SoftbufferRendererOptions, Error = impl std::error::Error>,
    ) -> SoftbufferWindowRenderer<R> {
        SoftbufferWindowRenderer {
            render_state: RenderState::Suspended,
            window_handle: None,
            tools: tools(renderer),
            config: config
                .try_into()
                .expect("Invalid Softbuffer renderer configuration"),
            width: 0,
            height: 0,
            shown: None,
        }
    }
}

impl<Renderer: ImageRenderer + Send + 'static> RenderContext for SoftbufferWindowRenderer<Renderer> {
    fn try_register_custom_resource(
        &mut self,
        resource: Box<dyn std::any::Any>,
    ) -> Result<anyrender::ResourceId, anyrender::RegisterResourceError> {
        lock(&self.tools).renderer.try_register_custom_resource(resource)
    }

    fn unregister_resource(&mut self, resource_id: anyrender::ResourceId) {
        lock(&self.tools).renderer.unregister_resource(resource_id);
    }
}
impl<Renderer: ImageRenderer + Send + 'static> WindowRenderer for SoftbufferWindowRenderer<Renderer> {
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
            lock(&self.tools).painter.reset();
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
        let mut guard = lock(&self.tools);
        let tools = &mut *guard;
        // the buffer does not hold the frame before: draw everything
        if surface_buffer.age() != 1 {
            tools.painter.reset();
        }
        let changed = tools.painter.draw(&mut tools.renderer, scene, self.config.base_color, &mut surface_buffer, self.width.max(1), self.height.max(1));
        if !changed.is_empty() {
            tools.drawn = Instant::now();
            if !std::mem::replace(&mut tools.watched, true) {
                watch(self.tools.clone());
            }
        }
        drop(guard);
        let changed = rects(&changed);
        // the window may have been asked to show itself again: do it from time to time, even when nothing is new
        if changed.is_empty() && self.shown.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            let _ = surface_buffer.present();
        } else if changed.is_empty() {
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
fn pace(shown: &mut Option<Instant>) {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmFlush() -> i32;
        }
        // SAFETY: takes nothing and only waits
        if unsafe { DwmFlush() } == 0 {
            *shown = Some(Instant::now());
            return;
        }
    }
    const FRAME: Duration = Duration::from_micros(8_000);
    if let Some(left) = shown.and_then(|t| FRAME.checked_sub(t.elapsed())) {
        std::thread::sleep(left);
    }
    *shown = Some(Instant::now());
}

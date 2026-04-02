use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::{
    Color as GpuColor, CommandEncoderDescriptor, CompositeAlphaMode, CurrentSurfaceTexture, Device,
    DeviceDescriptor, ExperimentalFeatures, Features, Instance, Limits, LoadOp, MemoryHints,
    Operations, PowerPreference, PresentMode, Queue, RenderPassColorAttachment,
    RenderPassDescriptor, RequestAdapterOptions, StoreOp, Surface, SurfaceConfiguration,
    TextureUsages, Trace,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::terminal::TerminalRenderer;
use crate::{
    Action, AssetHint, Color, Frame, Game, GameMetadata, InitContext, InputState, RenderCommand,
    TimeState, UpdateContext,
};

pub struct Engine<G: Game> {
    game: G,
    init_context: InitContext,
    time: TimeState,
    initialized: bool,
}

impl<G: Game> Engine<G> {
    pub fn new(game: G) -> Self {
        Self {
            game,
            init_context: InitContext::default(),
            time: TimeState::default(),
            initialized: false,
        }
    }

    pub fn boot(&mut self) {
        if self.initialized {
            return;
        }

        self.game.init(&mut self.init_context);
        self.initialized = true;
    }

    pub fn metadata(&self) -> GameMetadata {
        self.game.metadata()
    }

    pub fn asset_hints(&self) -> &[AssetHint] {
        self.init_context.asset_hints()
    }

    pub fn tick(&mut self, input: InputState, dt: Duration) -> Frame {
        if !self.initialized {
            self.boot();
        }

        self.time.advance(dt);

        let update_context = UpdateContext {
            input: &input,
            time: &self.time,
        };

        self.game.update(&update_context);

        let mut frame = Frame::default();
        self.game.render(&mut frame);
        frame
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }

    pub fn run(self) -> Result<(), Box<dyn Error>> {
        let event_loop = EventLoop::new()?;
        let mut app = RuntimeApp::new(self);
        event_loop.run_app(&mut app)?;
        Ok(())
    }
}

struct RuntimeApp<G: Game> {
    engine: Engine<G>,
    window: Option<Arc<Window>>,
    window_id: Option<WindowId>,
    gpu: Option<GpuState<'static>>,
    pending_input: InputState,
    last_tick_at: Instant,
}

impl<G: Game> RuntimeApp<G> {
    fn new(engine: Engine<G>) -> Self {
        Self {
            engine,
            window: None,
            window_id: None,
            gpu: None,
            pending_input: InputState::default(),
            last_tick_at: Instant::now(),
        }
    }

    fn window_attributes(&self) -> WindowAttributes {
        let metadata = self.engine.metadata();
        Window::default_attributes()
            .with_title(format!("{} {}", metadata.title, metadata.version))
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            .with_min_inner_size(LogicalSize::new(640.0, 360.0))
    }

    fn render(&mut self, _event_loop: &ActiveEventLoop) {
        let Some(window) = self.window.as_ref() else {
            return;
        };

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let now = Instant::now();
        let dt = now.duration_since(self.last_tick_at);
        self.last_tick_at = now;

        let input = std::mem::take(&mut self.pending_input);
        let frame = self.engine.tick(input, dt);

        match gpu.render(&frame) {
            RenderOutcome::Ok => {}
            RenderOutcome::NeedsResize => gpu.resize(window.inner_size()),
            RenderOutcome::Skip => {}
        }
    }
}

impl<G: Game> ApplicationHandler for RuntimeApp<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        event_loop.set_control_flow(ControlFlow::Poll);

        let window = Arc::new(
            event_loop
                .create_window(self.window_attributes())
                .expect("failed to create window"),
        );
        self.window_id = Some(window.id());
        self.last_tick_at = Instant::now();

        let gpu =
            pollster::block_on(GpuState::new(window.clone())).expect("failed to create gpu state");

        self.window = Some(window);
        self.gpu = Some(gpu);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if Some(window_id) != self.window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size);
                }
            }
            WindowEvent::RedrawRequested => self.render(event_loop),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && !event.repeat {
                    if let Some(action) = map_key_to_action(&event.physical_key) {
                        self.pending_input.press(action);
                    }

                    if matches!(event.physical_key, PhysicalKey::Code(KeyCode::Escape)) {
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }
}

fn map_key_to_action(key: &PhysicalKey) -> Option<Action> {
    match key {
        PhysicalKey::Code(KeyCode::ArrowLeft) | PhysicalKey::Code(KeyCode::KeyA) => {
            Some(Action::MoveLeft)
        }
        PhysicalKey::Code(KeyCode::ArrowRight) | PhysicalKey::Code(KeyCode::KeyD) => {
            Some(Action::MoveRight)
        }
        PhysicalKey::Code(KeyCode::ArrowUp) | PhysicalKey::Code(KeyCode::KeyW) => {
            Some(Action::MoveUp)
        }
        PhysicalKey::Code(KeyCode::ArrowDown) | PhysicalKey::Code(KeyCode::KeyS) => {
            Some(Action::MoveDown)
        }
        PhysicalKey::Code(KeyCode::Enter) | PhysicalKey::Code(KeyCode::Space) => {
            Some(Action::Confirm)
        }
        PhysicalKey::Code(KeyCode::Backspace) => Some(Action::Cancel),
        _ => None,
    }
}

enum RenderOutcome {
    Ok,
    NeedsResize,
    Skip,
}

struct GpuState<'window> {
    _instance: Instance,
    surface: Surface<'window>,
    device: Device,
    queue: Queue,
    config: SurfaceConfiguration,
    size: PhysicalSize<u32>,
    terminal: TerminalRenderer,
}

impl GpuState<'static> {
    async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let size = clamp_size(window.inner_size());
        let instance = Instance::default();
        let surface = instance.create_surface(window)?;

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                label: Some("engine-device"),
                required_features: Features::empty(),
                required_limits: Limits::default(),
                experimental_features: ExperimentalFeatures::disabled(),
                memory_hints: MemoryHints::MemoryUsage,
                trace: Trace::Off,
            })
            .await?;

        let mut config = surface
            .get_default_config(&adapter, size.width, size.height)
            .ok_or("surface is not supported by the chosen adapter")?;
        config.usage = TextureUsages::RENDER_ATTACHMENT;
        config.present_mode = PresentMode::Fifo;
        config.alpha_mode = CompositeAlphaMode::Auto;
        surface.configure(&device, &config);

        let terminal = TerminalRenderer::new(&device, &queue, config.format);

        Ok(Self {
            _instance: instance,
            surface,
            device,
            queue,
            config,
            size,
            terminal,
        })
    }
}

impl GpuState<'_> {
    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.size = clamp_size(size);
        self.config.width = self.size.width;
        self.config.height = self.size.height;
        self.surface.configure(&self.device, &self.config);
    }

    fn render(&mut self, frame: &Frame) -> RenderOutcome {
        let surface_texture = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                frame
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                return RenderOutcome::NeedsResize
            }
            CurrentSurfaceTexture::Timeout
            | CurrentSurfaceTexture::Occluded
            | CurrentSurfaceTexture::Validation => {
                return RenderOutcome::Skip;
            }
        };

        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let clear = clear_color(frame);
        let instance_count =
            self.terminal
                .prepare(&self.device, &self.queue, frame, self.size, clear);
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("engine-command-encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("engine-terminal-pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(to_gpu_color(clear)),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.terminal.draw(&mut render_pass, instance_count);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        surface_texture.present();
        RenderOutcome::Ok
    }
}

fn clear_color(frame: &Frame) -> Color {
    frame
        .commands()
        .iter()
        .rev()
        .find_map(|command| match command {
            RenderCommand::Clear(color) => Some(*color),
            _ => None,
        })
        .unwrap_or(Color::BLACK)
}

fn to_gpu_color(color: Color) -> GpuColor {
    GpuColor {
        r: color.r as f64,
        g: color.g as f64,
        b: color.b as f64,
        a: color.a as f64,
    }
}

fn clamp_size(size: PhysicalSize<u32>) -> PhysicalSize<u32> {
    PhysicalSize::new(size.width.max(1), size.height.max(1))
}

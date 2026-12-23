//! The window, and what the player does in it. This runs on the program's first thread, as the
//! system wants it. The game runs on another and sends its pictures here.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Icon, Window, WindowId};

use crate::canvas::Canvas;
use crate::keys;
use crate::stage::SCALE;

pub const TITLE: &str = "ReDisAbuse";

/// What the player does.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A key or a mouse button, by its number in `keys`.
    Key { code: i32, down: bool },
    /// Where the mouse is in the picture.
    Pointer { x: f32, y: f32 },
    /// Steps away from the player.
    Wheel(f32),
    Focus(bool),
    /// A file that was dropped onto the window.
    File(PathBuf),
    Close,
}

/// What the game wants from the window.
#[derive(Clone, Debug)]
pub enum Order {
    /// There is a new picture.
    Picture,
    Tube(bool),
    /// Makes the darker colours brighter (below 1) or darker.
    Gamma(f32),
    Fullscreen(bool),
    /// Lets the player pick a file. It comes back as `Input::File`.
    ChooseDisc,
    Quit,
}

/// Hands pictures from the game to the window.
pub struct Frames {
    slot: Mutex<Slot>,
    taken: Condvar,
}

struct Slot {
    canvas: Canvas,
    fresh: bool,
}

impl Frames {
    pub fn new() -> Frames {
        Frames { slot: Mutex::new(Slot { canvas: Canvas::new(1, 1), fresh: false }), taken: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Swaps in the next picture as soon as the window has taken the last one. A window that nobody
    /// can see takes none, so this does not wait for long.
    pub fn give(&self, canvas: &mut Canvas) {
        let slot = self.lock();
        let wait = self.taken.wait_timeout_while(slot, Duration::from_millis(100), |s| s.fresh);
        let mut slot = wait.unwrap_or_else(PoisonError::into_inner).0;
        std::mem::swap(&mut slot.canvas, canvas);
        slot.fresh = true;
    }
}

/// What the shader needs to know. It has the same layout there.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Setup {
    window: [f32; 2],
    picture: [f32; 2],
    tube: f32,
    lines: f32,
    gamma: f32,
    unused: f32,
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    setup: wgpu::Buffer,
    /// The picture, its size and how the shader gets to it.
    picture: Option<(wgpu::Texture, (i32, i32), wgpu::BindGroup)>,
}

impl Gpu {
    fn new(window: Arc<Window>) -> Result<Gpu, String> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let options = wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
        let wanted = wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wanted)).map_err(|e| e.to_string())?;

        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("The graphics card cannot draw to this window")?;
        // The picture's colours are ready to show, so nothing may convert them.
        let formats = surface.get_capabilities(&adapter).formats;
        let plain = |f: &&wgpu::TextureFormat| {
            matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)
        };
        if let Some(format) = formats.iter().find(plain) {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::include_wgsl!("picture.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("paint"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let setup = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Setup>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Gpu { surface, device, queue, config, pipeline, layout, sampler, setup, picture: None })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            (self.config.width, self.config.height) = (size.width, size.height);
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn take(&mut self, canvas: &Canvas) {
        let size = wgpu::Extent3d { width: canvas.w as u32, height: canvas.h as u32, depth_or_array_layers: 1 };
        if self.picture.as_ref().is_none_or(|p| p.1 != (canvas.w, canvas.h)) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.setup.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.picture = Some((texture, (canvas.w, canvas.h), bind));
        }
        if let Some((texture, _, _)) = &self.picture {
            let rows = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * canvas.w as u32),
                rows_per_image: None,
            };
            self.queue.write_texture(texture.as_image_copy(), bytemuck::cast_slice(&canvas.pixels), rows, size);
        }
    }

    fn draw(&mut self, window: &Window, tube: bool, gamma: f32) {
        use wgpu::CurrentSurfaceTexture::*;
        let target = match self.surface.get_current_texture() {
            Success(t) | Suboptimal(t) => t,
            Outdated | Lost => {
                self.surface.configure(&self.device, &self.config);
                window.request_redraw();
                return;
            }
            Timeout | Occluded | Validation => return,
        };
        let Some((_, (w, h), bind)) = &self.picture else { return };
        let setup = Setup {
            window: [self.config.width as f32, self.config.height as f32],
            picture: [*w as f32, *h as f32],
            tube: tube as i32 as f32,
            lines: *h as f32 / SCALE as f32,
            gamma,
            unused: 0.0,
        };
        self.queue.write_buffer(&self.setup, 0, bytemuck::bytes_of(&setup));
        let view = target.texture.create_view(&Default::default());
        let mut work = self.device.create_command_encoder(&Default::default());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.queue.submit([work.finish()]);
        window.pre_present_notify();
        self.queue.present(target);
    }
}

struct App {
    frames: Arc<Frames>,
    inputs: Sender<Input>,
    /// The size of the picture that is on the window.
    picture: (i32, i32),
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    tube: bool,
    gamma: f32,
    fullscreen: bool,
    /// The window is on the screen.
    shown: bool,
    failed: Option<String>,
}

impl App {
    fn send(&self, input: Input) {
        // Nobody listens any more once the game has ended.
        let _ = self.inputs.send(input);
    }

    fn pointer(&self, at: PhysicalPosition<f64>) -> Option<Input> {
        let size = self.window.as_ref()?.inner_size();
        let (w, h) = (self.picture.0 as f64, self.picture.1 as f64);
        let scale = (size.width as f64 / w).min(size.height as f64 / h);
        if scale <= 0.0 {
            return None;
        }
        Some(Input::Pointer {
            x: ((at.x - size.width as f64 / 2.0) / scale + w / 2.0) as f32,
            y: ((at.y - size.height as f64 / 2.0) / scale + h / 2.0) as f32,
        })
    }

    /// Shows the newest picture, or the last one again.
    fn draw(&mut self) {
        let (Some(gpu), Some(window)) = (&mut self.gpu, &self.window) else { return };
        let mut slot = self.frames.lock();
        if std::mem::take(&mut slot.fresh) {
            self.picture = (slot.canvas.w, slot.canvas.h);
            gpu.take(&slot.canvas);
        }
        drop(slot);
        self.frames.taken.notify_one();
        gpu.draw(window, self.tube, self.gamma);
    }

    fn choose_disc(&self) {
        let Some(window) = &self.window else { return };
        window.set_cursor_visible(true);
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(&**window)
            .set_title("Choose your Abuse disc image, or ABUSE.EXE on the disc")
            .add_filter("Abuse disc", &["iso", "bin", "img", "exe", "dat"])
            .add_filter("All files", &["*"])
            .pick_file();
        // The window goes on while the player looks for the file.
        let (window, inputs) = (window.clone(), self.inputs.clone());
        std::thread::spawn(move || {
            let file = pollster::block_on(dialog);
            window.set_cursor_visible(false);
            if let Some(file) = file {
                let _ = inputs.send(Input::File(file.path().to_path_buf()));
            }
        });
    }
}

impl ApplicationHandler<Order> for App {
    fn resumed(&mut self, system: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (w, h) = self.picture;
        // As large as fits, in whole steps of half the picture.
        let mut size = LogicalSize::new(w as f64 * 1.5, h as f64 * 1.5);
        if let Some(monitor) = system.primary_monitor().or_else(|| system.available_monitors().next()) {
            let room: LogicalSize<f64> = monitor.size().to_logical(monitor.scale_factor());
            let fits = (room.width * 0.92 / w as f64).min(room.height * 0.86 / h as f64);
            let scale = ((fits * 2.0).floor() / 2.0).clamp(0.5, 4.0);
            size = LogicalSize::new(w as f64 * scale, h as f64 * scale);
        }
        let look = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(size)
            .with_min_inner_size(LogicalSize::new(w as f64 / 2.0, h as f64 / 2.0))
            .with_window_icon(icon())
            // It shows up together with its first picture.
            .with_visible(false)
            .with_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
        let window = match system.create_window(look) {
            Ok(w) => Arc::new(w),
            Err(why) => {
                self.failed = Some(why.to_string());
                return system.exit();
            }
        };
        window.set_cursor_visible(false);
        match Gpu::new(window.clone()) {
            Ok(gpu) => self.gpu = Some(gpu),
            Err(why) => {
                self.failed = Some(why);
                return system.exit();
            }
        }
        self.window = Some(window);
    }

    fn user_event(&mut self, system: &ActiveEventLoop, order: Order) {
        match order {
            Order::Picture => {}
            Order::Tube(on) => self.tube = on,
            Order::Gamma(gamma) => self.gamma = gamma,
            Order::Fullscreen(on) => self.fullscreen = on,
            Order::ChooseDisc => return self.choose_disc(),
            Order::Quit => return system.exit(),
        }
        let Some(window) = self.window.clone() else { return };
        if let Order::Fullscreen(on) = order {
            window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        } else if self.shown {
            window.request_redraw();
        } else if let Order::Picture = order {
            self.draw();
            window.set_visible(true);
            self.shown = true;
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if let Some(code) = key_code(key).filter(|_| !event.repeat) {
                        self.send(Input::Key { code, down: event.state == ElementState::Pressed });
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let code = match button {
                    MouseButton::Left => keys::MOUSE_LEFT,
                    MouseButton::Right => keys::MOUSE_RIGHT,
                    MouseButton::Middle => keys::MOUSE_MIDDLE,
                    _ => return,
                };
                self.send(Input::Key { code, down: state == ElementState::Pressed });
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(input) = self.pointer(position) {
                    self.send(input);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.send(Input::Wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(d) => d.y as f32 / 60.0,
            })),
            WindowEvent::Focused(on) => self.send(Input::Focus(on)),
            WindowEvent::DroppedFile(path) => self.send(Input::File(path)),
            WindowEvent::CloseRequested => self.send(Input::Close),
            _ => {}
        }
    }
}

/// The gun sight of the game, drawn here because the window needs it before there is a disc.
fn icon() -> Option<Icon> {
    const SIZE: i32 = 32;
    let mut pixels = Vec::new();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = ((2 * x - SIZE + 1).abs(), (2 * y - SIZE + 1).abs());
            let distance = ((dx * dx + dy * dy) as f32).sqrt();
            let ring = (19.0..25.0).contains(&distance);
            let cross = dx.min(dy) <= 2 && (9..31).contains(&dx.max(dy));
            let color = match () {
                _ if ring || cross => [0xff, 0x92, 0x3e, 0xff],
                _ if distance < 30.0 => [0x0b, 0x11, 0x1b, 0xff],
                _ => [0; 4],
            };
            pixels.extend(color);
        }
    }
    Icon::from_rgba(pixels, SIZE as u32, SIZE as u32).ok()
}

fn key_code(key: KeyCode) -> Option<i32> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR,
        KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    const FUNCTIONS: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    if let Some(i) = LETTERS.iter().position(|k| *k == key) {
        return Some('a' as i32 + i as i32);
    }
    if let Some(i) = DIGITS.iter().position(|k| *k == key) {
        return Some('0' as i32 + i as i32);
    }
    if let Some(i) = FUNCTIONS.iter().position(|k| *k == key) {
        return Some(if i < 10 { keys::F1 + i as i32 } else { keys::F11 + i as i32 - 10 });
    }
    Some(match key {
        Backspace => keys::BACKSPACE,
        Tab => keys::TAB,
        Enter | NumpadEnter => keys::ENTER,
        Escape => keys::ESC,
        Space => keys::SPACE,
        ArrowUp => keys::UP,
        ArrowDown => keys::DOWN,
        ArrowLeft => keys::LEFT,
        ArrowRight => keys::RIGHT,
        ControlLeft => keys::CTRL_L,
        ControlRight => keys::CTRL_R,
        AltLeft => keys::ALT_L,
        AltRight => keys::ALT_R,
        ShiftLeft => keys::SHIFT_L,
        ShiftRight => keys::SHIFT_R,
        CapsLock => keys::CAPS,
        NumLock => keys::NUM_LOCK,
        Home => keys::HOME,
        End => keys::END,
        Delete => keys::DEL,
        Insert => keys::INSERT,
        PageUp => keys::PAGE_UP,
        PageDown => keys::PAGE_DOWN,
        Comma => ',' as i32,
        Period => '.' as i32,
        Slash => '/' as i32,
        Semicolon => ';' as i32,
        Quote => '\'' as i32,
        Minus | NumpadSubtract => '-' as i32,
        Equal | NumpadAdd => '=' as i32,
        Backquote => '`' as i32,
        _ => return None,
    })
}

/// Makes the window's side of the program. The game uses the proxy to reach it.
pub fn event_loop() -> Result<(EventLoop<Order>, EventLoopProxy<Order>), String> {
    let events = EventLoop::with_user_event().build().map_err(|e| e.to_string())?;
    let proxy = events.create_proxy();
    Ok((events, proxy))
}

/// Shows the window until the game is over.
pub fn run(
    events: EventLoop<Order>,
    frames: Arc<Frames>,
    inputs: Sender<Input>,
    picture: (i32, i32),
    fullscreen: bool,
) -> Result<(), String> {
    let mut app =
        App { frames, inputs, picture, window: None, gpu: None, tube: false, gamma: 1.0, fullscreen, shown: false, failed: None };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.failed.map_or(Ok(()), Err)
}

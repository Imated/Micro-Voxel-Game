#![allow(clippy::missing_errors_doc)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::while_float)]
#![allow(clippy::cast_precision_loss)]
use crate::AppRunner::Running;
use crate::app::App;
use crate::util::constants::FIXED_DELTA_TIME;
use anyhow::Context;
use glam::Vec2;
use rayon::ThreadPoolBuilder;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};
use tracing::{Level, info};
use tracing_subscriber::EnvFilter;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::PhysicalKey::Code;
use winit::window::Fullscreen::Borderless;
use winit::window::{Window, WindowAttributes, WindowId};

mod app;
mod debug_ui;
mod ecs;
mod physics;
mod rendering;
mod util;
mod world;

#[derive(Default)]
pub enum AppRunner {
    #[default]
    Uninitialized,
    Running {
        app: Box<App>,
        window: Arc<Window>,
        delta_time: Duration,
        last_frame: Instant,
        accumulator: f32,
    },
    Failed(anyhow::Error),
}

impl AppRunner {
    fn init(event_loop: &ActiveEventLoop) -> anyhow::Result<Self> {
        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("Micro Voxels - R u s t")
                        .with_fullscreen(Some(Borderless(None)))
                        .with_inner_size(PhysicalSize::new(800, 600)),
                )
                .context("Failed to create window")?,
        );

        Ok(Running {
            app: Box::new(App::new(window.clone()).context("Failed to launch app")?),
            window,
            delta_time: Duration::ZERO,
            last_frame: Instant::now(),
            accumulator: 0.0,
        })
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, err: anyhow::Error) {
        *self = Self::Failed(err);
        event_loop.exit();
    }
}

impl ApplicationHandler for AppRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !matches!(self, Self::Uninitialized) {
            return;
        }

        match Self::init(event_loop) {
            Ok(running) => *self = running,
            Err(err) => self.fail(event_loop, err),
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Running {
            app,
            window,
            delta_time,
            last_frame,
            accumulator,
        } = self
        else {
            return;
        };

        if let Err(err) = app.on_window_event(&event) {
            self.fail(event_loop, err);
            return;
        }

        match event {
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                *delta_time = now - *last_frame;
                *last_frame = now;

                *accumulator += delta_time.as_secs_f32();
                while *accumulator >= FIXED_DELTA_TIME {
                    app.fixed_update(FIXED_DELTA_TIME);
                    *accumulator -= FIXED_DELTA_TIME;
                }
                app.update(delta_time.as_secs_f32());

                if let Err(err) = app.render().context("Failed to render frame") {
                    self.fail(event_loop, err);
                    return;
                }

                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                let (Some(width), Some(height)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                else {
                    return;
                };

                app.on_resize(width, height);
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: Code(code),
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } => {
                app.on_key_event(code, state.is_pressed());
            }
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Running { app, .. } = self else {
            return;
        };

        if let DeviceEvent::MouseMotion { delta } = event {
            app.on_mouse_moved(Vec2::new(delta.0 as f32, delta.1 as f32));
        }
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_ansi(true)
        .with_env_filter(EnvFilter::from_default_env().add_directive(Level::INFO.into()))
        .init();
    info!("Starting app...");
    // set rayon to leave some cores free so it dont lag as much
    let threads = available_parallelism().map_or(4, NonZeroUsize::get);
    ThreadPoolBuilder::new()
        .num_threads(threads.saturating_sub(2).max(1))
        .build_global()?;
    let event_loop = EventLoop::new()?;
    let mut runner = AppRunner::default();
    event_loop.run_app(&mut runner)?;

    if let AppRunner::Failed(err) = runner {
        return Err(err);
    }

    Ok(())
}

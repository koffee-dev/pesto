//! Thread wrapper around `Core`. Every call returns immediately; commands run in order on the
//! render thread. Queued frame requests collapse into one so rendering never falls behind input.

use super::commands::{Command, EngineConfig, Event};
use super::core::Core;
use crate::gpu::GpuContext;
use glam::UVec2;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Creates a window surface on the render thread (platform glue supplies it).
pub type SurfaceFactory = Box<dyn FnOnce(&wgpu::Instance) -> Result<wgpu::Surface<'static>, String> + Send>;

pub enum SurfaceTarget {
    /// Render into a texture and keep the latest frame for `Engine::read_offscreen` (desktop, tests).
    Offscreen { size: UVec2 },
    /// Render into a platform window surface.
    Window { create: SurfaceFactory, size: UVec2 },
}

enum Msg {
    Cmd(Command),
    Attach(SurfaceTarget),
    Resize(UVec2),
    Detach,
    Sync(Sender<()>),
}

pub struct Engine {
    tx: Option<Sender<Msg>>,
    events: Receiver<Event>,
    frame: Arc<Mutex<Option<Vec<u32>>>>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(config: EngineConfig) -> Self {
        let (tx, rx) = channel::<Msg>();
        let (etx, events) = channel::<Event>();
        let frame = Arc::new(Mutex::new(None));
        let frame_for_thread = frame.clone();
        let thread = std::thread::Builder::new()
            .name("pesto-render".into())
            .spawn(move || {
                let gpu = match pollster::block_on(GpuContext::headless()) {
                    Ok(g) => Arc::new(g),
                    Err(e) => {
                        log::error!("GPU unavailable: {e}");
                        let _ = etx.send(Event::Error(format!("GPU unavailable: {e}")));
                        return;
                    }
                };
                let info = gpu.adapter.get_info();
                log::info!("GPU: {} ({:?}, {:?})", info.name, info.backend, info.device_type);
                let mut core = Core::new(gpu, config);
                run(&mut core, rx, &etx, frame_for_thread);
            })
            .expect("spawn render thread");
        Self { tx: Some(tx), events, frame, thread: Some(thread) }
    }

    fn post(&self, m: Msg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }

    pub fn send(&self, cmd: Command) {
        self.post(Msg::Cmd(cmd));
    }

    pub fn attach(&self, target: SurfaceTarget) {
        self.post(Msg::Attach(target));
    }

    pub fn resize(&self, size: UVec2) {
        self.post(Msg::Resize(size));
    }

    pub fn detach(&self) {
        self.post(Msg::Detach);
    }

    /// Blocks until every message sent before this call has been handled.
    pub fn sync(&self) {
        let (tx, rx) = channel();
        self.post(Msg::Sync(tx));
        let _ = rx.recv();
    }

    pub fn poll_events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Copies the latest offscreen frame (ARGB, row-major) into `dst`; false if none or size differs.
    pub fn read_offscreen(&self, dst: &mut [u32]) -> bool {
        match self.frame.lock().expect("frame lock").as_ref() {
            Some(f) if f.len() == dst.len() => {
                dst.copy_from_slice(f);
                true
            }
            _ => false,
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(core: &mut Core, rx: Receiver<Msg>, events: &Sender<Event>, frame: Arc<Mutex<Option<Vec<u32>>>>) {
    while let Ok(first) = rx.recv() {
        // Handle everything already queued; render at most one frame, after the input.
        let mut batch = vec![first];
        batch.extend(rx.try_iter());
        let last_frame = batch.iter().rposition(|m| matches!(m, Msg::Cmd(Command::RequestFrame { .. })));
        for (i, m) in batch.into_iter().enumerate() {
            match m {
                Msg::Cmd(Command::RequestFrame { .. }) if Some(i) != last_frame => {}
                Msg::Cmd(c) => core.handle(c),
                Msg::Attach(SurfaceTarget::Offscreen { size }) => core.attach_offscreen(size, frame.clone()),
                Msg::Attach(SurfaceTarget::Window { create, size }) => match create(&core.gpu().instance) {
                    Ok(surface) => {
                        log::info!("window surface attached ({}x{})", size.x, size.y);
                        core.attach_surface(surface, size)
                    }
                    Err(e) => {
                        log::error!("surface: {e}");
                        let _ = events.send(Event::Error(format!("surface: {e}")));
                    }
                },
                Msg::Resize(size) => core.resize(size),
                Msg::Detach => core.detach(),
                Msg::Sync(reply) => {
                    for e in core.take_events() {
                        let _ = events.send(e);
                    }
                    let _ = reply.send(());
                }
            }
        }
        for e in core.take_events() {
            if let Event::Error(msg) = &e {
                log::error!("{msg}");
            }
            let _ = events.send(e);
        }
    }
}

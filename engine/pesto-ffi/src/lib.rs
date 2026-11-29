//! JNI bindings shared by Android and the desktop JVM (`pesto.engine.PestoNative`).
//!
//! Every entry point catches panics and turns them into a Java `RuntimeException`, so a bug in the
//! engine never aborts the app process.

#[cfg(target_os = "android")]
mod android;
#[cfg(windows)]
mod pen_windows;

use glam::{UVec2, Vec2};
use jni::objects::{JClass, JFloatArray, JIntArray, JLongArray, JObject, JString, ReleaseMode};
use jni::sys::{jboolean, jint, jlong, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, SurfaceTarget};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

/// Floats per input sample crossing JNI: x, y (canvas px), pressure, tilt, orientation.
pub const SAMPLE_STRIDE: usize = 5;

pub struct NativeEngine {
    engine: Engine,
    /// Errors raised on this side of the bridge (bad JSON), delivered with the engine's events.
    local_events: Mutex<Vec<Event>>,
    #[cfg(target_os = "android")]
    window: Mutex<Option<ndk::native_window::NativeWindow>>,
    #[cfg(windows)]
    pen: pen_windows::PenTap,
}

/// Runs `f`, converting a panic into a Java exception and returning `default`.
fn guard<T>(env: &mut JNIEnv, default: T, f: impl FnOnce(&mut JNIEnv) -> T) -> T {
    match catch_unwind(AssertUnwindSafe(|| f(env))) {
        Ok(v) => v,
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "engine panic".into());
            let _ = env.throw_new("java/lang/RuntimeException", format!("pesto engine: {msg}"));
            default
        }
    }
}

/// # Safety
/// `h` must be a handle returned by `create` and not yet destroyed.
unsafe fn native<'a>(h: jlong) -> &'a NativeEngine {
    unsafe { &*(h as *const NativeEngine) }
}

fn push_local_error(n: &NativeEngine, msg: String) {
    n.local_events.lock().expect("local events").push(Event::Error(msg));
}

fn tool_kind(t: jint) -> ToolKind {
    match t {
        1 => ToolKind::StylusEraser,
        2 => ToolKind::Finger,
        3 => ToolKind::Mouse,
        _ => ToolKind::Stylus,
    }
}

fn phase(p: jint) -> StrokePhase {
    match p {
        0 => StrokePhase::Down,
        2 => StrokePhase::Up,
        3 => StrokePhase::Cancel,
        _ => StrokePhase::Move,
    }
}

/// Reads `count` samples (stride `SAMPLE_STRIDE`) without copying the Java arrays.
fn read_samples(env: &mut JNIEnv, data: &JFloatArray, times: &JLongArray, count: jint) -> Vec<InputSample> {
    let count = count.max(0) as usize;
    if count == 0 {
        return Vec::new();
    }
    // SAFETY: the arrays are only read, and released before any other JNI call.
    let floats = unsafe { env.get_array_elements_critical(data, ReleaseMode::NoCopyBack) }.expect("sample array");
    let f: Vec<f32> = floats.iter().take(count * SAMPLE_STRIDE).copied().collect();
    drop(floats);
    let longs = unsafe { env.get_array_elements_critical(times, ReleaseMode::NoCopyBack) }.expect("time array");
    let t: Vec<i64> = longs.iter().take(count).copied().collect();
    drop(longs);
    (0..count.min(t.len()).min(f.len() / SAMPLE_STRIDE))
        .map(|i| {
            let s = &f[i * SAMPLE_STRIDE..(i + 1) * SAMPLE_STRIDE];
            InputSample { pos: Vec2::new(s[0], s[1]), pressure: s[2], tilt: s[3], orientation: s[4], time_ns: t[i] }
        })
        .collect()
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_version(env: JNIEnv, _class: JClass) -> jstring {
    env.new_string(pesto_engine::VERSION).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_create(mut env: JNIEnv, _class: JClass, config_json: JString) -> jlong {
    guard(&mut env, 0, |env| {
        #[cfg(target_os = "android")]
        android_logger::init_once(android_logger::Config::default()
                .with_tag("pesto")
                .with_max_level(log::LevelFilter::Debug)
                .with_filter(android_logger::FilterBuilder::new().parse("info,pesto_engine=debug").build()));
        let json: String = env.get_string(&config_json).map(Into::into).unwrap_or_default();
        let config: EngineConfig = serde_json::from_str(&json).unwrap_or_default();
        let n = NativeEngine {
            engine: Engine::start(config),
            local_events: Mutex::new(Vec::new()),
            #[cfg(target_os = "android")]
            window: Mutex::new(None),
            #[cfg(windows)]
            pen: pen_windows::PenTap::default(),
        };
        Box::into_raw(Box::new(n)) as jlong
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_destroy(mut env: JNIEnv, _class: JClass, h: jlong) {
    guard(&mut env, (), |_| {
        if h != 0 {
            // SAFETY: handle from `create`; Kotlin calls destroy exactly once.
            drop(unsafe { Box::from_raw(h as *mut NativeEngine) });
        }
    })
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_pesto_engine_PestoNative_stroke(
    mut env: JNIEnv,
    _class: JClass,
    h: jlong,
    phase_id: jint,
    tool: jint,
    samples: JFloatArray,
    times: JLongArray,
    count: jint,
    predicted: JFloatArray,
    predicted_times: JLongArray,
    predicted_count: jint,
) {
    guard(&mut env, (), |env| {
        let s = read_samples(env, &samples, &times, count);
        let p = read_samples(env, &predicted, &predicted_times, predicted_count);
        let n = unsafe { native(h) };
        n.engine.send(Command::Stroke { phase: phase(phase_id), tool: tool_kind(tool), samples: s, predicted: p });
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_command(mut env: JNIEnv, _class: JClass, h: jlong, json: JString) {
    guard(&mut env, (), |env| {
        let text: String = env.get_string(&json).map(Into::into).unwrap_or_default();
        let n = unsafe { native(h) };
        match serde_json::from_str::<Command>(&text) {
            Ok(cmd) => n.engine.send(cmd),
            Err(e) => push_local_error(n, format!("bad command {text}: {e}")),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_requestFrame(mut env: JNIEnv, _class: JClass, h: jlong, vsync_ns: jlong) {
    guard(&mut env, (), |_| unsafe { native(h) }.engine.send(Command::RequestFrame { vsync_ns }))
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_sync(mut env: JNIEnv, _class: JClass, h: jlong) {
    guard(&mut env, (), |_| unsafe { native(h) }.engine.sync())
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_pollEvents(mut env: JNIEnv, _class: JClass, h: jlong) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let n = unsafe { native(h) };
        let mut events = std::mem::take(&mut *n.local_events.lock().expect("local events"));
        events.extend(n.engine.poll_events());
        let json = serde_json::to_string(&events).unwrap_or_else(|_| "[]".into());
        env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_attachOffscreen(mut env: JNIEnv, _class: JClass, h: jlong, w: jint, hgt: jint) {
    guard(&mut env, (), |_| {
        unsafe { native(h) }.engine.attach(SurfaceTarget::Offscreen { size: UVec2::new(w.max(1) as u32, hgt.max(1) as u32) })
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_resize(mut env: JNIEnv, _class: JClass, h: jlong, w: jint, hgt: jint) {
    guard(&mut env, (), |_| unsafe { native(h) }.engine.resize(UVec2::new(w.max(1) as u32, hgt.max(1) as u32)))
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_detachSurface(mut env: JNIEnv, _class: JClass, h: jlong) {
    guard(&mut env, (), |_| {
        let n = unsafe { native(h) };
        n.engine.send(Command::SurfaceLost);
        n.engine.detach();
        // The surface must be gone before the window it points at is released.
        n.engine.sync();
        #[cfg(target_os = "android")]
        n.window.lock().expect("window").take();
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_readOffscreen(mut env: JNIEnv, _class: JClass, h: jlong, dst: JIntArray) -> jboolean {
    guard(&mut env, JNI_FALSE, |env| {
        let len = env.get_array_length(&dst).unwrap_or(0).max(0) as usize;
        let mut buf = vec![0u32; len];
        if !unsafe { native(h) }.engine.read_offscreen(&mut buf) {
            return JNI_FALSE;
        }
        // SAFETY: u32 and i32 have the same layout; this reinterprets ARGB words.
        let ints: &[i32] = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const i32, buf.len()) };
        if env.set_int_array_region(&dst, 0, ints).is_ok() { JNI_TRUE } else { JNI_FALSE }
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_attachAndroidSurface(
    mut env: JNIEnv,
    _class: JClass,
    h: jlong,
    surface: JObject,
    w: jint,
    hgt: jint,
) {
    guard(&mut env, (), |env| {
        #[cfg(target_os = "android")]
        android::attach_surface(env, unsafe { native(h) }, &surface, w, hgt);
        #[cfg(not(target_os = "android"))]
        {
            let _ = (env, h, &surface, w, hgt);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_installPenHook(mut env: JNIEnv, _class: JClass, h: jlong, hwnd: jlong) -> jboolean {
    guard(&mut env, JNI_FALSE, |_| {
        #[cfg(windows)]
        {
            if unsafe { native(h) }.pen.install(hwnd as isize) { JNI_TRUE } else { JNI_FALSE }
        }
        #[cfg(not(windows))]
        {
            let _ = (h, hwnd);
            JNI_FALSE
        }
    })
}

/// Copies pen samples captured since the last call: floats stride 6 (screen x, screen y, pressure,
/// tilt, orientation, flags [1 = eraser end, 2 = barrel button, 4 = in contact]) and timestamps
/// (System.nanoTime clock). Returns the number of samples written.
#[no_mangle]
pub extern "system" fn Java_pesto_engine_PestoNative_readPenSamples(
    mut env: JNIEnv,
    _class: JClass,
    h: jlong,
    dst: JFloatArray,
    times: JLongArray,
) -> jint {
    guard(&mut env, 0, |env| {
        #[cfg(windows)]
        {
            let cap = (env.get_array_length(&dst).unwrap_or(0).max(0) as usize / 6).min(env.get_array_length(&times).unwrap_or(0).max(0) as usize);
            let samples = unsafe { native(h) }.pen.drain(cap);
            let mut f = Vec::with_capacity(samples.len() * 6);
            let mut t = Vec::with_capacity(samples.len());
            for s in &samples {
                f.extend_from_slice(&[s.x, s.y, s.pressure, s.tilt, s.orientation, s.flags as f32]);
                t.push(s.time_ns);
            }
            let _ = env.set_float_array_region(&dst, 0, &f);
            let _ = env.set_long_array_region(&times, 0, &t);
            samples.len() as jint
        }
        #[cfg(not(windows))]
        {
            let _ = (env, h, &dst, &times);
            0
        }
    })
}

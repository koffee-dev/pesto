//! Android surface glue: `android.view.Surface` -> `ANativeWindow` -> wgpu surface.

use crate::NativeEngine;
use glam::UVec2;
use jni::objects::JObject;
use jni::sys::jint;
use jni::JNIEnv;
use pesto_engine::runtime::SurfaceTarget;
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::ptr::NonNull;

pub fn attach_surface(env: &mut JNIEnv, n: &NativeEngine, surface: &JObject, w: jint, h: jint) {
    // SAFETY: `surface` is a live android.view.Surface passed from SurfaceHolder.Callback.
    let Some(window) = (unsafe { ndk::native_window::NativeWindow::from_surface(env.get_raw(), surface.as_raw()) }) else {
        crate::push_local_error(n, "could not get ANativeWindow from Surface".into());
        return;
    };
    // Raw address so the closure is Send; the window outlives the surface (see below).
    let addr = window.ptr().as_ptr() as usize;
    // Keep our reference to the window until the surface is detached.
    *n.window.lock().expect("window") = Some(window);
    let create = Box::new(move |instance: &wgpu::Instance| {
        let raw_window_handle = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(NonNull::new(addr as *mut std::ffi::c_void).ok_or("null window")?));
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
            raw_window_handle,
        };
        // SAFETY: the NativeWindow stays referenced in `NativeEngine::window` until detach, which
        // drops the wgpu surface first (detachSurface syncs before releasing the window).
        unsafe { instance.create_surface_unsafe(target) }.map_err(|e| e.to_string())
    });
    n.engine.attach(SurfaceTarget::Window { create, size: UVec2::new(w.max(1) as u32, h.max(1) as u32) });
}

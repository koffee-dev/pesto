//! Windows pen input for the desktop test build. AWT reports pens as plain mice, so this hooks the
//! Compose window (and its child windows) and reads full-rate `WM_POINTER` pen data: sub-pixel
//! position, pressure, tilt, rotation, eraser end and barrel button. Messages are passed on
//! unchanged, so AWT still sees its mouse events.

use std::collections::VecDeque;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
use windows_sys::Win32::UI::Input::Pointer::{GetPointerDeviceRects, GetPointerPenInfoHistory, POINTER_PEN_INFO};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE};

const SUBCLASS_ID: usize = 0x5E57_0001;
/// Samples kept if Kotlin stops reading (about 2 s at 240 Hz).
const MAX_QUEUED: usize = 512;
const PEN_FLAG_BARREL: u32 = 0x1;
const PEN_FLAG_INVERTED: u32 = 0x2;
const PEN_FLAG_ERASER: u32 = 0x4;
const POINTER_FLAG_INCONTACT: u32 = 0x4;
const PEN_MASK_PRESSURE: u32 = 0x1;
const PEN_MASK_TILT_X: u32 = 0x4;

#[derive(Clone, Copy, Debug)]
pub struct PenSample {
    /// Screen pixels (physical), sub-pixel.
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub tilt: f32,
    pub orientation: f32,
    /// 1 = eraser end, 2 = barrel button, 4 = in contact.
    pub flags: u32,
    /// QueryPerformanceCounter-based ns, same clock as Java's System.nanoTime on Windows.
    pub time_ns: i64,
}

#[derive(Default)]
pub struct PenTap {
    queue: Box<Mutex<VecDeque<PenSample>>>,
}

fn qpc_to_ns(count: u64) -> i64 {
    let mut freq = 0i64;
    // SAFETY: valid out-pointer.
    unsafe { QueryPerformanceFrequency(&mut freq) };
    if freq <= 0 {
        return 0;
    }
    ((count as i128 * 1_000_000_000) / freq as i128) as i64
}

/// Maps HIMETRIC device coordinates to sub-pixel screen coordinates.
fn subpixel(info: &POINTER_PEN_INFO) -> (f32, f32) {
    let p = &info.pointerInfo;
    let mut dev: RECT = unsafe { std::mem::zeroed() };
    let mut disp: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: valid out-pointers; source device handle comes from the pointer info.
    let ok = unsafe { GetPointerDeviceRects(p.sourceDevice, &mut dev, &mut disp) } != 0;
    let dw = (dev.right - dev.left) as f32;
    let dh = (dev.bottom - dev.top) as f32;
    if !ok || dw <= 0.0 || dh <= 0.0 {
        let POINT { x, y } = p.ptPixelLocation;
        return (x as f32, y as f32);
    }
    let hm = p.ptHimetricLocationRaw;
    let x = disp.left as f32 + (hm.x - dev.left) as f32 * (disp.right - disp.left) as f32 / dw;
    let y = disp.top as f32 + (hm.y - dev.top) as f32 * (disp.bottom - disp.top) as f32 / dh;
    (x, y)
}

fn to_sample(info: &POINTER_PEN_INFO) -> PenSample {
    let pressure = if info.penMask & PEN_MASK_PRESSURE != 0 { info.pressure as f32 / 1024.0 } else { 1.0 };
    let (tilt, orientation) = if info.penMask & PEN_MASK_TILT_X != 0 {
        let (tx, ty) = ((info.tiltX as f32).to_radians(), (info.tiltY as f32).to_radians());
        let lean = (tx.tan().powi(2) + ty.tan().powi(2)).sqrt().atan();
        (lean, ty.atan2(tx))
    } else {
        (0.0, 0.0)
    };
    let mut flags = 0;
    if info.penFlags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED) != 0 {
        flags |= 1;
    }
    if info.penFlags & PEN_FLAG_BARREL != 0 {
        flags |= 2;
    }
    if info.pointerInfo.pointerFlags & POINTER_FLAG_INCONTACT != 0 {
        flags |= 4;
    }
    let (x, y) = subpixel(info);
    PenSample { x, y, pressure: pressure.clamp(0.0, 1.0), tilt, orientation, flags, time_ns: qpc_to_ns(info.pointerInfo.PerformanceCount) }
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data: usize) -> LRESULT {
    if matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
        let pointer_id = (wparam & 0xFFFF) as u32;
        let mut count: u32 = 64;
        let mut buf: [POINTER_PEN_INFO; 64] = unsafe { std::mem::zeroed() };
        // SAFETY: buffer has `count` entries. Fails (returns 0) for non-pen pointers.
        if unsafe { GetPointerPenInfoHistory(pointer_id, &mut count, buf.as_mut_ptr()) } != 0 {
            let queue = unsafe { &*(data as *const Mutex<VecDeque<PenSample>>) };
            if let Ok(mut q) = queue.lock() {
                // History is newest-first.
                for info in buf[..count as usize].iter().rev() {
                    if q.len() >= MAX_QUEUED {
                        q.pop_front();
                    }
                    q.push_back(to_sample(info));
                }
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn hook_child(hwnd: HWND, data: LPARAM) -> i32 {
    unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data as usize) };
    1
}

impl PenTap {
    /// Hooks `hwnd` and all its child windows. Returns false if the top window could not be hooked.
    pub fn install(&self, hwnd: isize) -> bool {
        let data = &*self.queue as *const Mutex<VecDeque<PenSample>> as usize;
        let top = hwnd as HWND;
        // SAFETY: the queue is boxed and lives as long as the engine; the window belongs to this
        // process. Subclasses are removed when the windows are destroyed.
        let ok = unsafe { SetWindowSubclass(top, Some(subclass_proc), SUBCLASS_ID, data) } != 0;
        unsafe { EnumChildWindows(top, Some(hook_child), data as LPARAM) };
        ok
    }

    /// Removes up to `max` queued samples, oldest first.
    pub fn drain(&self, max: usize) -> Vec<PenSample> {
        let mut q = self.queue.lock().expect("pen queue");
        let n = max.min(q.len());
        q.drain(..n).collect()
    }
}

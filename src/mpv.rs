//! Minimal hand-written bindings to libmpv (client + OpenGL render API).
//!
//! libmpv is the only native dependency of Kino. It brings FFmpeg's decoders,
//! hardware decoding, and libass/PGS subtitle rendering, which is what lets the
//! client direct play almost any file the server has.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

#[repr(C)]
pub struct mpv_handle {
    _p: [u8; 0],
}
#[repr(C)]
pub struct mpv_render_context {
    _p: [u8; 0],
}

pub const MPV_FORMAT_NONE: c_int = 0;
pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

const MPV_RENDER_PARAM_INVALID: c_int = 0;
const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
const MPV_RENDER_PARAM_X11_DISPLAY: c_int = 8;
const MPV_RENDER_PARAM_WL_DISPLAY: c_int = 9;
const MPV_RENDER_UPDATE_FRAME: u64 = 1;

#[repr(C)]
struct mpv_render_param {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct mpv_opengl_init_params {
    get_proc_address: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
    get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
struct mpv_opengl_fbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

#[repr(C)]
struct mpv_event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct mpv_event_property {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct mpv_event_end_file {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

#[cfg_attr(target_os = "windows", link(name = "mpv"))]
#[cfg_attr(not(target_os = "windows"), link(name = "mpv"))]
unsafe extern "C" {
    fn mpv_create() -> *mut mpv_handle;
    fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
    fn mpv_terminate_destroy(ctx: *mut mpv_handle);
    fn mpv_error_string(error: c_int) -> *const c_char;
    fn mpv_free(data: *mut c_void);
    fn mpv_set_option_string(ctx: *mut mpv_handle, name: *const c_char, data: *const c_char) -> c_int;
    fn mpv_set_property(ctx: *mut mpv_handle, name: *const c_char, format: c_int, data: *mut c_void) -> c_int;
    fn mpv_set_property_string(ctx: *mut mpv_handle, name: *const c_char, data: *const c_char) -> c_int;
    fn mpv_get_property(ctx: *mut mpv_handle, name: *const c_char, format: c_int, data: *mut c_void) -> c_int;
    fn mpv_get_property_string(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char;
    fn mpv_observe_property(ctx: *mut mpv_handle, reply_userdata: u64, name: *const c_char, format: c_int) -> c_int;
    fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
    fn mpv_command_async(ctx: *mut mpv_handle, reply_userdata: u64, args: *mut *const c_char) -> c_int;
    fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
    fn mpv_set_wakeup_callback(ctx: *mut mpv_handle, cb: Option<unsafe extern "C" fn(*mut c_void)>, d: *mut c_void);

    fn mpv_render_context_create(res: *mut *mut mpv_render_context, mpv: *mut mpv_handle, params: *mut mpv_render_param) -> c_int;
    fn mpv_render_context_set_update_callback(
        ctx: *mut mpv_render_context,
        callback: Option<unsafe extern "C" fn(*mut c_void)>,
        callback_ctx: *mut c_void,
    );
    fn mpv_render_context_update(ctx: *mut mpv_render_context) -> u64;
    fn mpv_render_context_render(ctx: *mut mpv_render_context, params: *mut mpv_render_param) -> c_int;
    fn mpv_render_context_report_swap(ctx: *mut mpv_render_context);
    fn mpv_render_context_free(ctx: *mut mpv_render_context);
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

pub fn error_string(code: i32) -> String {
    unsafe { CStr::from_ptr(mpv_error_string(code)).to_string_lossy().into_owned() }
}

/// Events the app cares about, already decoded into Rust values.
#[derive(Debug, Clone)]
pub enum Event {
    StartFile,
    FileLoaded,
    PlaybackRestart,
    /// reason: 0 eof, 2 stop, 3 quit, 4 error, 5 redirect
    EndFile { reason: i32, error: i32 },
    Prop(String, PropValue),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum PropValue {
    None,
    Flag(bool),
    Int(i64),
    Double(f64),
    Str(String),
}

/// Callback invoked from mpv's threads; must only do something cheap and thread-safe
/// (we request an egui repaint).
pub type Waker = Box<dyn Fn() + Send + Sync>;

unsafe extern "C" fn wake_trampoline(d: *mut c_void) {
    unsafe {
        let w = &*(d as *const Waker);
        w();
    }
}

pub struct Mpv {
    handle: *mut mpv_handle,
    // Kept alive for the lifetime of the handle; mpv holds a raw pointer to it.
    _waker: Option<Box<Waker>>,
}

// mpv's client API is thread-safe.
unsafe impl Send for Mpv {}

impl Mpv {
    pub fn new(options: &[(&str, &str)]) -> Result<Self, String> {
        // libmpv requires the C numeric locale.
        #[cfg(unix)]
        unsafe {
            unsafe extern "C" {
                fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
            }
            #[cfg(target_os = "linux")]
            const LC_NUMERIC: c_int = 1;
            #[cfg(not(target_os = "linux"))]
            const LC_NUMERIC: c_int = 4;
            setlocale(LC_NUMERIC, c"C".as_ptr());
        }
        let handle = unsafe { mpv_create() };
        if handle.is_null() {
            return Err("mpv_create failed".into());
        }
        let m = Mpv { handle, _waker: None };
        for (k, v) in options {
            let r = unsafe { mpv_set_option_string(handle, cstr(k).as_ptr(), cstr(v).as_ptr()) };
            if r < 0 {
                eprintln!("mpv: option {k}={v} rejected: {}", error_string(r));
            }
        }
        let r = unsafe { mpv_initialize(handle) };
        if r < 0 {
            return Err(format!("mpv_initialize: {}", error_string(r)));
        }
        Ok(m)
    }

    pub fn set_waker(&mut self, waker: Waker) {
        let b = Box::new(waker);
        let p = &*b as *const Waker as *mut c_void;
        unsafe { mpv_set_wakeup_callback(self.handle, Some(wake_trampoline), p) };
        self._waker = Some(b);
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let owned: Vec<CString> = args.iter().map(|a| cstr(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());
        let r = unsafe { mpv_command(self.handle, ptrs.as_mut_ptr()) };
        if r < 0 { Err(error_string(r)) } else { Ok(()) }
    }

    pub fn command_async(&self, args: &[&str]) {
        let owned: Vec<CString> = args.iter().map(|a| cstr(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());
        unsafe { mpv_command_async(self.handle, 0, ptrs.as_mut_ptr()) };
    }

    pub fn set_str(&self, name: &str, value: &str) {
        let r = unsafe { mpv_set_property_string(self.handle, cstr(name).as_ptr(), cstr(value).as_ptr()) };
        if r < 0 {
            eprintln!("mpv: set {name}={value}: {}", error_string(r));
        }
    }

    pub fn set_flag(&self, name: &str, value: bool) {
        let mut v: c_int = value as c_int;
        unsafe { mpv_set_property(self.handle, cstr(name).as_ptr(), MPV_FORMAT_FLAG, &mut v as *mut _ as *mut c_void) };
    }

    pub fn set_double(&self, name: &str, value: f64) {
        let mut v = value;
        unsafe { mpv_set_property(self.handle, cstr(name).as_ptr(), MPV_FORMAT_DOUBLE, &mut v as *mut _ as *mut c_void) };
    }

    pub fn set_int(&self, name: &str, value: i64) {
        let mut v = value;
        unsafe { mpv_set_property(self.handle, cstr(name).as_ptr(), MPV_FORMAT_INT64, &mut v as *mut _ as *mut c_void) };
    }

    pub fn get_str(&self, name: &str) -> Option<String> {
        unsafe {
            let p = mpv_get_property_string(self.handle, cstr(name).as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            mpv_free(p as *mut c_void);
            Some(s)
        }
    }

    pub fn get_double(&self, name: &str) -> Option<f64> {
        let mut v = 0f64;
        let r = unsafe { mpv_get_property(self.handle, cstr(name).as_ptr(), MPV_FORMAT_DOUBLE, &mut v as *mut _ as *mut c_void) };
        (r >= 0).then_some(v)
    }

    pub fn observe(&self, name: &str, format: c_int) {
        unsafe { mpv_observe_property(self.handle, 0, cstr(name).as_ptr(), format) };
    }

    /// Drain pending events without blocking.
    pub fn poll_events(&self) -> Vec<Event> {
        let mut out = Vec::new();
        loop {
            let ev = unsafe { &*mpv_wait_event(self.handle, 0.0) };
            match ev.event_id {
                MPV_EVENT_NONE => break,
                MPV_EVENT_SHUTDOWN => out.push(Event::Shutdown),
                MPV_EVENT_START_FILE => out.push(Event::StartFile),
                MPV_EVENT_FILE_LOADED => out.push(Event::FileLoaded),
                MPV_EVENT_PLAYBACK_RESTART => out.push(Event::PlaybackRestart),
                MPV_EVENT_END_FILE => {
                    let d = unsafe { &*(ev.data as *const mpv_event_end_file) };
                    out.push(Event::EndFile { reason: d.reason, error: d.error });
                }
                MPV_EVENT_PROPERTY_CHANGE => {
                    let p = unsafe { &*(ev.data as *const mpv_event_property) };
                    let name = unsafe { CStr::from_ptr(p.name).to_string_lossy().into_owned() };
                    let val = unsafe {
                        if p.data.is_null() {
                            PropValue::None
                        } else {
                            match p.format {
                                MPV_FORMAT_FLAG => PropValue::Flag(*(p.data as *const c_int) != 0),
                                MPV_FORMAT_INT64 => PropValue::Int(*(p.data as *const i64)),
                                MPV_FORMAT_DOUBLE => PropValue::Double(*(p.data as *const f64)),
                                MPV_FORMAT_STRING => {
                                    let s = *(p.data as *const *const c_char);
                                    PropValue::Str(CStr::from_ptr(s).to_string_lossy().into_owned())
                                }
                                _ => PropValue::None,
                            }
                        }
                    };
                    out.push(Event::Prop(name, val));
                }
                _ => {}
            }
        }
        out
    }

    pub fn raw(&self) -> *mut mpv_handle {
        self.handle
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe { mpv_terminate_destroy(self.handle) };
    }
}

pub type GetProcAddress = std::sync::Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

unsafe extern "C" fn proc_trampoline(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe {
        let f = &*(ctx as *const GetProcAddress);
        f(CStr::from_ptr(name)) as *mut c_void
    }
}

/// Native display handle passed to mpv for hardware decoding interop.
pub enum NativeDisplay {
    None,
    Wayland(*mut c_void),
    X11(*mut c_void),
}

pub struct RenderContext {
    ctx: *mut mpv_render_context,
    _gpa: Box<GetProcAddress>,
    _waker: Box<Waker>,
}

impl RenderContext {
    /// Must be called with the GL context current. `mpv` must outlive this.
    pub fn new(mpv: &Mpv, gpa: GetProcAddress, display: NativeDisplay, on_update: Waker) -> Result<Self, String> {
        let gpa = Box::new(gpa);
        let mut init = mpv_opengl_init_params {
            get_proc_address: Some(proc_trampoline),
            get_proc_address_ctx: &*gpa as *const GetProcAddress as *mut c_void,
        };
        let api = c"opengl";
        let mut params = vec![
            mpv_render_param { kind: MPV_RENDER_PARAM_API_TYPE, data: api.as_ptr() as *mut c_void },
            mpv_render_param { kind: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, data: &mut init as *mut _ as *mut c_void },
        ];
        match display {
            NativeDisplay::Wayland(p) => params.push(mpv_render_param { kind: MPV_RENDER_PARAM_WL_DISPLAY, data: p }),
            NativeDisplay::X11(p) => params.push(mpv_render_param { kind: MPV_RENDER_PARAM_X11_DISPLAY, data: p }),
            NativeDisplay::None => {}
        }
        params.push(mpv_render_param { kind: MPV_RENDER_PARAM_INVALID, data: ptr::null_mut() });
        let mut ctx = ptr::null_mut();
        let r = unsafe { mpv_render_context_create(&mut ctx, mpv.raw(), params.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("mpv_render_context_create: {}", error_string(r)));
        }
        let waker = Box::new(on_update);
        unsafe {
            mpv_render_context_set_update_callback(ctx, Some(wake_trampoline), &*waker as *const Waker as *mut c_void)
        };
        Ok(RenderContext { ctx, _gpa: gpa, _waker: waker })
    }

    /// True if a new frame should be rendered.
    pub fn wants_frame(&self) -> bool {
        unsafe { mpv_render_context_update(self.ctx) & MPV_RENDER_UPDATE_FRAME != 0 }
    }

    /// Render the current video frame into `fbo` (w x h, pixels). GL context must be current.
    pub fn render(&self, fbo: u32, w: i32, h: i32, flip_y: bool) {
        let mut f = mpv_opengl_fbo { fbo: fbo as c_int, w, h, internal_format: 0 };
        let mut flip: c_int = flip_y as c_int;
        let mut params = [
            mpv_render_param { kind: MPV_RENDER_PARAM_OPENGL_FBO, data: &mut f as *mut _ as *mut c_void },
            mpv_render_param { kind: MPV_RENDER_PARAM_FLIP_Y, data: &mut flip as *mut _ as *mut c_void },
            mpv_render_param { kind: MPV_RENDER_PARAM_INVALID, data: ptr::null_mut() },
        ];
        unsafe { mpv_render_context_render(self.ctx, params.as_mut_ptr()) };
    }

    pub fn report_swap(&self) {
        unsafe { mpv_render_context_report_swap(self.ctx) };
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        unsafe {
            mpv_render_context_set_update_callback(self.ctx, None, ptr::null_mut());
            mpv_render_context_free(self.ctx);
        }
    }
}

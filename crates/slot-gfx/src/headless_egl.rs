use crate::surface::{GfxError, Surface, OUT_H, OUT_W};
use libloading::Library;
use std::ffi::{c_char, c_void, CString};

type Ptr = *mut c_void;

const PLATFORM_SURFACELESS_MESA: u32 = 0x31DD;
const OPENGL_API: u32 = 0x30A2;
const NONE: i32 = 0x3038;
const CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const CONTEXT_MINOR_VERSION: i32 = 0x30FB;
const CONTEXT_OPENGL_PROFILE_MASK: i32 = 0x30FD;
const CORE_PROFILE_BIT: i32 = 1;

type GetProcAddress = unsafe extern "C" fn(*const c_char) -> *const c_void;
type GetPlatformDisplay = unsafe extern "C" fn(u32, Ptr, *const i32) -> Ptr;
type Initialize = unsafe extern "C" fn(Ptr, *mut i32, *mut i32) -> u32;
type BindApi = unsafe extern "C" fn(u32) -> u32;
type CreateContext = unsafe extern "C" fn(Ptr, Ptr, Ptr, *const i32) -> Ptr;
type DestroyContext = unsafe extern "C" fn(Ptr, Ptr) -> u32;
type MakeCurrent = unsafe extern "C" fn(Ptr, Ptr, Ptr, Ptr) -> u32;

/// An offscreen context on Mesa's surfaceless platform, so the picture tests run on a Linux
/// machine without a display. It asks for the core profile the macOS one uses.
pub struct HeadlessSurface {
    display: Ptr,
    context: Ptr,
    make_current: MakeCurrent,
    destroy_context: DestroyContext,
    get_proc_address: GetProcAddress,
    /// Never unloaded: whatever outlives the surface still holds its gl entry points.
    _lib: std::mem::ManuallyDrop<Library>,
}

unsafe fn sym<T: Copy>(lib: &Library, name: &str) -> Result<T, GfxError> {
    lib.get::<T>(name.as_bytes())
        .map(|f| *f)
        .map_err(|e| GfxError::Context(format!("{name}: {e}")))
}

impl HeadlessSurface {
    pub fn new() -> Result<Self, GfxError> {
        let null = std::ptr::null_mut();
        unsafe {
            let lib = Library::new("libEGL.so.1")
                .map_err(|e| GfxError::Context(format!("libEGL: {e}")))?;
            let get_platform_display: GetPlatformDisplay = sym(&lib, "eglGetPlatformDisplay")?;
            let initialize: Initialize = sym(&lib, "eglInitialize")?;
            let bind_api: BindApi = sym(&lib, "eglBindAPI")?;
            let create_context: CreateContext = sym(&lib, "eglCreateContext")?;
            let destroy_context: DestroyContext = sym(&lib, "eglDestroyContext")?;
            let make_current: MakeCurrent = sym(&lib, "eglMakeCurrent")?;
            let get_proc_address: GetProcAddress = sym(&lib, "eglGetProcAddress")?;

            let display = get_platform_display(PLATFORM_SURFACELESS_MESA, null, std::ptr::null());
            if display.is_null()
                || initialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0
            {
                return Err(GfxError::Context("no surfaceless egl display".into()));
            }
            if bind_api(OPENGL_API) == 0 {
                return Err(GfxError::Context("egl has no desktop opengl".into()));
            }
            let attrs = [
                CONTEXT_MAJOR_VERSION,
                3,
                CONTEXT_MINOR_VERSION,
                3,
                CONTEXT_OPENGL_PROFILE_MASK,
                CORE_PROFILE_BIT,
                NONE,
            ];
            let context = create_context(display, null, null, attrs.as_ptr());
            if context.is_null() {
                return Err(GfxError::Context("no core profile egl context".into()));
            }
            let surface = HeadlessSurface {
                display,
                context,
                make_current,
                destroy_context,
                get_proc_address,
                _lib: std::mem::ManuallyDrop::new(lib),
            };
            surface.bind(context)?;
            Ok(surface)
        }
    }

    fn bind(&self, context: Ptr) -> Result<(), GfxError> {
        let null = std::ptr::null_mut();
        match unsafe { (self.make_current)(self.display, null, null, context) } {
            0 => Err(GfxError::Context(
                "could not make the context current".into(),
            )),
            _ => Ok(()),
        }
    }
}

impl Surface for HeadlessSurface {
    fn make_current(&mut self) -> Result<(), GfxError> {
        self.bind(self.context)
    }

    fn window_size(&self) -> (u32, u32) {
        (OUT_W, OUT_H)
    }

    fn swap(&mut self) -> Result<(), GfxError> {
        unsafe { gl::Flush() };
        Ok(())
    }

    fn proc_address(&self, name: &str) -> *const c_void {
        match CString::new(name) {
            Ok(name) => unsafe { (self.get_proc_address)(name.as_ptr()) },
            Err(_) => std::ptr::null(),
        }
    }
}

impl Drop for HeadlessSurface {
    fn drop(&mut self) {
        let _ = self.bind(std::ptr::null_mut());
        unsafe { (self.destroy_context)(self.display, self.context) };
    }
}

//! OpenGL submission counters for the renderer audit.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct GlMetrics {
    /// Draw commands submitted to the desktop OpenGL backend.
    pub draw_calls: u64,
    /// Client payload passed to buffer creation or update. Empty allocation contributes zero.
    pub buffer_upload_bytes: u64,
    /// Unpadded pixel payload passed to image creation or update.
    pub texture_upload_bytes: u64,
    /// Logical storage of live texture images defined since installation.
    /// Excludes engine bootstrap textures, renderbuffers and driver allocation overhead.
    pub resident_texture_bytes: u64,
    /// Calls whose image layout or storage this recorder could not size.
    pub unsupported_texture_calls: u64,
}

impl GlMetrics {
    pub(crate) fn delta_since(self, before: Self) -> Self {
        Self {
            draw_calls: self.draw_calls - before.draw_calls,
            buffer_upload_bytes: self.buffer_upload_bytes - before.buffer_upload_bytes,
            texture_upload_bytes: self.texture_upload_bytes - before.texture_upload_bytes,
            resident_texture_bytes: self.resident_texture_bytes,
            unsupported_texture_calls: self.unsupported_texture_calls
                - before.unsupported_texture_calls,
        }
    }
}

#[cfg(all(target_os = "windows", target_pointer_width = "64"))]
mod windows {
    use super::GlMetrics;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::{CString, c_char, c_void};
    use std::marker::PhantomData;
    use std::mem::transmute;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use macroquad::window::{
        get_internal_gl,
        miniquad::{Backend, gl::*},
    };

    const GL_ACTIVE_TEXTURE: GLenum = 0x84E0;
    type RawProc = unsafe extern "C" fn();
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    #[link(name = "opengl32")]
    unsafe extern "system" {
        fn wglGetProcAddress(name: *const c_char) -> *const c_void;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *const c_void;
        fn GetProcAddress(module: *const c_void, name: *const c_char) -> *const c_void;
    }

    struct State {
        // Original driver entry points from the current window's WGL context.
        originals: Vec<RawProc>,
        metrics: GlMetrics,
        active_unit: usize,
        bindings: Vec<[GLuint; 2]>,
        levels: HashMap<(GLuint, GLenum, GLint), u64>,
    }

    impl State {
        fn texture(&self, target: GLenum) -> Option<GLuint> {
            let name = self.bindings.get(self.active_unit)?[binding_index(target)?];
            (name != 0).then_some(name)
        }

        fn delete_texture(&mut self, name: GLuint) {
            self.levels.retain(|&(texture, _, _), bytes| {
                if texture == name {
                    self.metrics.resident_texture_bytes -= *bytes;
                }
                texture != name
            });
            for unit in &mut self.bindings {
                for bound in unit {
                    if *bound == name {
                        *bound = 0;
                    }
                }
            }
        }
    }

    fn binding_index(target: GLenum) -> Option<usize> {
        match target {
            GL_TEXTURE_2D => Some(0),
            GL_TEXTURE_CUBE_MAP
            | GL_TEXTURE_CUBE_MAP_POSITIVE_X..=GL_TEXTURE_CUBE_MAP_NEGATIVE_Z => Some(1),
            _ => None,
        }
    }

    fn texture_storage(internal: GLenum, source_type: GLenum) -> Option<u64> {
        match internal {
            GL_R8 | GL_RED | GL_ALPHA => Some(1),
            GL_RGB8 | GL_RGB => Some(3),
            GL_RGBA8 | GL_RGBA | GL_DEPTH_COMPONENT32 => Some(4),
            GL_RGBA16F => Some(8),
            GL_DEPTH_COMPONENT16 => Some(2),
            GL_DEPTH_COMPONENT => match source_type {
                GL_UNSIGNED_SHORT => Some(2),
                GL_FLOAT | GL_UNSIGNED_INT => Some(4),
                _ => None,
            },
            _ => None,
        }
    }

    fn source_pixel_bytes(format: GLenum, source_type: GLenum) -> Option<u64> {
        let components = match format {
            GL_ALPHA | GL_RED | GL_DEPTH_COMPONENT => 1,
            GL_RGB => 3,
            GL_RGBA => 4,
            _ => return None,
        };
        let component_bytes = match source_type {
            GL_UNSIGNED_BYTE => 1,
            GL_UNSIGNED_SHORT => 2,
            GL_UNSIGNED_INT | GL_FLOAT => 4,
            _ => return None,
        };
        Some(components * component_bytes)
    }

    macro_rules! registry {
        ($( $name:ident => $hook:ident ),+ $(,)?) => {
            #[allow(non_camel_case_types)]
            enum Hook { $( $name ),+ }

            const HOOK_NAMES: &[&str] = &[$(stringify!($name)),+];

            fn intercepted(name: &str) -> Option<RawProc> {
                match name {
                    // Miniquad erases native signatures in its loader, then restores each
                    // to the exact C signature at dispatch. The hooks use those signatures.
                    $( stringify!($name) => Some(unsafe { transmute::<*const (), RawProc>($hook as *const ()) }), )+
                    _ => None,
                }
            }
        };
    }

    registry! {
        glDrawElementsInstanced => draw_elements_instanced,
        glBufferData => buffer_data,
        glBufferSubData => buffer_sub_data,
        glActiveTexture => active_texture,
        glBindTexture => bind_texture,
        glTexImage2D => tex_image_2d,
        glTexSubImage2D => tex_sub_image_2d,
        glDeleteTextures => delete_textures,
        glGenerateMipmap => generate_mipmap,
    }

    macro_rules! original {
        ($name:ident, ($($native:ty),*), |$state:ident| $update:block) => {{
            let proc = STATE.with_borrow_mut(|slot| {
                let $state = slot.as_mut().expect("GL counter running outside its context thread");
                $update
                $state.originals[Hook::$name as usize]
            });
            // These addresses come from WGL or OpenGL32 and use the system ABI.
            unsafe { transmute::<RawProc, unsafe extern "system" fn($($native),*)>(proc) }
        }};
    }

    extern "C" fn draw_elements_instanced(
        mode: GLenum,
        count: GLsizei,
        ty: GLenum,
        indices: *const c_void,
        instances: GLsizei,
    ) {
        let draw = original!(
            glDrawElementsInstanced,
            (GLenum, GLsizei, GLenum, *const c_void, GLsizei),
            |state| {
                state.metrics.draw_calls += 1;
            }
        );
        unsafe { draw(mode, count, ty, indices, instances) }
    }

    extern "C" fn buffer_data(
        target: GLenum,
        size: GLsizeiptr,
        data: *const c_void,
        usage: GLenum,
    ) {
        let upload = original!(
            glBufferData,
            (GLenum, isize, *const c_void, GLenum),
            |state| {
                if !data.is_null() && size > 0 {
                    state.metrics.buffer_upload_bytes += size as u64;
                }
            }
        );
        // Miniquad 0.4.11 uses c_long for GLsizeiptr, while desktop GL uses a pointer-sized value.
        unsafe { upload(target, size as isize, data, usage) }
    }

    extern "C" fn buffer_sub_data(
        target: GLenum,
        offset: GLintptr,
        size: GLsizeiptr,
        data: *const c_void,
    ) {
        let upload = original!(
            glBufferSubData,
            (GLenum, isize, isize, *const c_void),
            |state| {
                if !data.is_null() && size > 0 {
                    state.metrics.buffer_upload_bytes += size as u64;
                }
            }
        );
        unsafe { upload(target, offset as isize, size as isize, data) }
    }

    extern "C" fn active_texture(texture: GLenum) {
        let activate = original!(glActiveTexture, (GLenum), |state| {
            state.active_unit = texture.wrapping_sub(GL_TEXTURE0) as usize;
        });
        unsafe { activate(texture) }
    }

    extern "C" fn bind_texture(target: GLenum, texture: GLuint) {
        let bind = original!(glBindTexture, (GLenum, GLuint), |state| {
            if let Some(unit) = state.bindings.get_mut(state.active_unit)
                && let Some(index) = binding_index(target)
            {
                unit[index] = texture;
            }
        });
        unsafe { bind(target, texture) }
    }

    extern "C" fn tex_image_2d(
        target: GLenum,
        level: GLint,
        internal: GLint,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        ty: GLenum,
        data: *const c_void,
    ) {
        let define = original!(
            glTexImage2D,
            (
                GLenum,
                GLint,
                GLint,
                GLsizei,
                GLsizei,
                GLint,
                GLenum,
                GLenum,
                *const c_void
            ),
            |state| {
                let area = u64::from(width.max(0) as u32) * u64::from(height.max(0) as u32);
                let upload_known = if data.is_null() {
                    true
                } else {
                    source_pixel_bytes(format, ty).is_some_and(|bytes| {
                        state.metrics.texture_upload_bytes += area * bytes;
                        true
                    })
                };
                let storage_known = state
                    .texture(target)
                    .zip(texture_storage(internal as GLenum, ty))
                    .is_some_and(|(texture, bytes)| {
                        let allocated = area * bytes;
                        let previous = state
                            .levels
                            .insert((texture, target, level), allocated)
                            .unwrap_or(0);
                        state.metrics.resident_texture_bytes =
                            state.metrics.resident_texture_bytes - previous + allocated;
                        true
                    });
                if !upload_known || !storage_known {
                    state.metrics.unsupported_texture_calls += 1;
                }
            }
        );
        unsafe {
            define(
                target, level, internal, width, height, border, format, ty, data,
            )
        }
    }

    extern "C" fn tex_sub_image_2d(
        target: GLenum,
        level: GLint,
        x: GLint,
        y: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        ty: GLenum,
        data: *const c_void,
    ) {
        let update = original!(
            glTexSubImage2D,
            (
                GLenum,
                GLint,
                GLint,
                GLint,
                GLsizei,
                GLsizei,
                GLenum,
                GLenum,
                *const c_void
            ),
            |state| {
                if !data.is_null() {
                    if let Some(bytes) = source_pixel_bytes(format, ty) {
                        let area = u64::from(width.max(0) as u32) * u64::from(height.max(0) as u32);
                        state.metrics.texture_upload_bytes += area * bytes;
                    } else {
                        state.metrics.unsupported_texture_calls += 1;
                    }
                }
            }
        );
        unsafe { update(target, level, x, y, width, height, format, ty, data) }
    }

    extern "C" fn delete_textures(count: GLsizei, names: *const GLuint) {
        let delete = original!(glDeleteTextures, (GLsizei, *const GLuint), |state| {
            if count > 0 {
                // Miniquad passes an initialized array of `count` names.
                for &name in unsafe { std::slice::from_raw_parts(names, count as usize) } {
                    state.delete_texture(name);
                }
            }
        });
        unsafe { delete(count, names) }
    }

    extern "C" fn generate_mipmap(target: GLenum) {
        let generate = original!(glGenerateMipmap, (GLenum), |state| {
            // The current renderer has no generated mip chains. Flag any new use.
            state.metrics.unsupported_texture_calls += 1;
        });
        unsafe { generate(target) }
    }

    fn get_proc(module: *const c_void, name: &str) -> Option<RawProc> {
        let name = CString::new(name).ok()?;
        let mut ptr = unsafe { wglGetProcAddress(name.as_ptr()) };
        if matches!(ptr as usize, 0..=3 | usize::MAX) {
            ptr = unsafe { GetProcAddress(module, name.as_ptr()) };
        }
        if ptr.is_null() {
            return None;
        }
        // WGL return values are driver entry points in the current context.
        Some(unsafe { transmute::<*const c_void, RawProc>(ptr) })
    }

    pub(crate) struct Recorder {
        opengl32: *const c_void,
        _window_thread_only: PhantomData<Rc<()>>,
    }

    impl Recorder {
        pub(crate) fn install() -> Option<Self> {
            // This entry point is called from the live Macroquad window thread, before assets load.
            let info = unsafe { get_internal_gl().quad_context.info() };
            if info.backend != Backend::OpenGl {
                return None;
            }
            let opengl32_name: Vec<u16> = "opengl32.dll".encode_utf16().chain([0]).collect();
            let opengl32 = unsafe { GetModuleHandleW(opengl32_name.as_ptr()) };
            if opengl32.is_null() {
                return None;
            }
            let originals: Vec<_> = HOOK_NAMES
                .iter()
                .map(|name| get_proc(opengl32, name))
                .collect::<Option<_>>()?;
            if INSTALLED
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
            {
                return None;
            }
            let mut units = 0;
            let mut active_texture = 0;
            unsafe {
                glGetIntegerv(GL_MAX_COMBINED_TEXTURE_IMAGE_UNITS, &mut units);
                glGetIntegerv(GL_ACTIVE_TEXTURE, &mut active_texture);
            }
            STATE.with_borrow_mut(|slot| {
                *slot = Some(State {
                    originals,
                    metrics: GlMetrics::default(),
                    active_unit: (active_texture as GLenum).wrapping_sub(GL_TEXTURE0) as usize,
                    bindings: vec![[0; 2]; units.max(0) as usize],
                    levels: HashMap::with_capacity(256),
                });
            });
            // Miniquad owns the GL dispatch. Reload it on its render thread only, preserving
            // native addresses for everything except these well-defined Miniquad call sites.
            load_gl_funcs(|name| intercepted(name).or_else(|| get_proc(opengl32, name)));
            Some(Self {
                opengl32,
                _window_thread_only: PhantomData,
            })
        }

        pub(crate) fn snapshot(&self) -> GlMetrics {
            STATE.with_borrow(|slot| slot.as_ref().expect("active GL counter").metrics)
        }
    }

    impl Drop for Recorder {
        fn drop(&mut self) {
            load_gl_funcs(|name| get_proc(self.opengl32, name));
            STATE.with_borrow_mut(|slot| *slot = None);
            INSTALLED.store(false, Ordering::Release);
        }
    }
}

#[cfg(all(target_os = "windows", target_pointer_width = "64"))]
pub(crate) use windows::Recorder;

#[cfg(not(all(target_os = "windows", target_pointer_width = "64")))]
pub(crate) enum Recorder {}

#[cfg(not(all(target_os = "windows", target_pointer_width = "64")))]
impl Recorder {
    pub(crate) fn install() -> Option<Self> {
        None
    }

    pub(crate) fn snapshot(&self) -> GlMetrics {
        match *self {}
    }
}

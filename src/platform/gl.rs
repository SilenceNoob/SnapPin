//! EGL resources stay on the Wayland/UI thread. One GL context and one egui
//! texture namespace are shared by all outputs.
use crate::i18n::tr;
use anyhow::{Context, Result};
use egui::{ClippedPrimitive, TexturesDelta, Vec2, epaint::Primitive};
use egui_glow::{Painter, glow};
use khronos_egl::{self as egl, API};
use std::{ptr, sync::Arc};
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};
use wayland_egl::WlEglSurface;

use crate::desktop::Screen;

pub struct Graphics {
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
    painter: Painter,
    // EGL owns no reference to its native Wayland display.
    _connection: Connection,
}

pub struct Target {
    display: egl::Display,
    surface: egl::Surface,
    _window: WlEglSurface,
}

impl Graphics {
    pub fn new(conn: &Connection) -> Result<Self> {
        const EGL_PLATFORM_WAYLAND_KHR: u32 = 0x31D8;
        // SAFETY: this connection uses wayland-client's system backend. We
        // retain a clone until after the EGL display has been terminated.
        let display = unsafe {
            API.get_platform_display(
                EGL_PLATFORM_WAYLAND_KHR,
                conn.backend().display_ptr().cast(),
                &[egl::ATTRIB_NONE],
            )?
        };
        API.initialize(display).context(tr::egl_failed())?;
        API.bind_api(egl::OPENGL_ES_API)?;
        let config = API
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE,
                    egl::WINDOW_BIT,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE,
                    8,
                    egl::GREEN_SIZE,
                    8,
                    egl::BLUE_SIZE,
                    8,
                    egl::ALPHA_SIZE,
                    8,
                    egl::DEPTH_SIZE,
                    0,
                    egl::STENCIL_SIZE,
                    0,
                    egl::SAMPLES,
                    0,
                    egl::NONE,
                ],
            )?
            .context(tr::no_gl_alpha())?;
        let context = API.create_context(
            display,
            config,
            None,
            &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
        )?;
        API.make_current(display, None, None, Some(context))
            .context(tr::egl_surfaceless())?;
        // SAFETY: GLES is current on this thread. All calls (including
        // destruction) stay on the same thread and use this context.
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                API.get_proc_address(name)
                    .map_or(ptr::null(), |p| p as *const _)
            })
        };
        let painter = Painter::new(Arc::new(gl), "", None, false)
            .map_err(|err| anyhow::anyhow!(tr::egui_failed(err)))?;
        Ok(Self {
            display,
            config,
            context,
            painter,
            _connection: conn.clone(),
        })
    }

    pub fn target(&self, parent: &WlSurface, size: [u32; 2]) -> Result<Target> {
        let window = WlEglSurface::new(parent.id(), size[0] as i32, size[1] as i32)?;
        // SAFETY: Target destroys the EGL surface before wl_egl_window. Its
        // owner drops both before the matching layer and wl_surface.
        let surface = unsafe {
            API.create_window_surface(self.display, self.config, window.ptr().cast_mut(), None)?
        };
        Ok(Target {
            display: self.display,
            surface,
            _window: window,
        })
    }

    pub fn max_texture(&self) -> usize {
        self.painter.max_texture_side()
    }

    pub fn paint<'a>(
        &mut self,
        targets: impl Iterator<Item = (Screen, &'a Target)>,
        mut jobs: Vec<ClippedPrimitive>,
        mut delta: TexturesDelta,
    ) -> Result<()> {
        for (id, updates) in delta.set.drain() {
            for update in updates {
                self.painter.set_texture(id, &update);
            }
        }
        let mut origin = Vec2::ZERO;
        for (screen, target) in targets {
            let surface = Some(target.surface);
            API.make_current(self.display, surface, surface, Some(self.context))?;
            // Don't block redraws of a second output behind the first one's
            // vblank. The event loop coalesces input before each draw.
            API.swap_interval(self.display, 0)?;
            let next = screen.rect.min.to_vec2();
            let shift = origin - next;
            translate(&mut jobs, shift);
            origin = next;
            self.painter.clear(screen.pixels, [0.; 4]);
            self.painter
                .paint_primitives(screen.pixels, screen.scale().x, &jobs);
            API.swap_buffers(self.display, target.surface)?;
        }
        API.make_current(self.display, None, None, Some(self.context))?;
        for id in delta.free.drain() {
            self.painter.free_texture(id)
        }
        Ok(())
    }
}

fn translate(jobs: &mut [ClippedPrimitive], by: Vec2) {
    if by == Vec2::ZERO {
        return;
    }
    for job in jobs {
        job.clip_rect = job.clip_rect.translate(by);
        match &mut job.primitive {
            Primitive::Mesh(m) => m.translate(by),
            Primitive::Clear(r) => *r = r.translate(by),
            Primitive::Callback(c) => c.rect = c.rect.translate(by),
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        let _ = API.destroy_surface(self.display, self.surface);
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        self.painter.destroy();
        let _ = API.make_current(self.display, None, None, None);
        let _ = API.destroy_context(self.display, self.context);
        let _ = API.terminate(self.display);
    }
}

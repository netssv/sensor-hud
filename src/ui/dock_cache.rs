//! Offscreen Cairo ImageSurface cache for 60 FPS Slider Dock slide animations.

use crate::ui::dock_math::{slide_translation, smoothstep, DockEdge};
use cairo::{Context, Format, ImageSurface, Operator};

pub struct DockSurfaceCache {
    surface: Option<ImageSurface>,
    dims: (i32, i32),
    dirty: bool,
}

impl Default for DockSurfaceCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DockSurfaceCache {
    pub fn new() -> Self {
        Self { surface: None, dims: (0, 0), dirty: true }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn ensure_rendered<F>(&mut self, w: i32, h: i32, draw_fn: F) -> Option<&ImageSurface>
    where
        F: FnOnce(&Context),
    {
        if w <= 0 || h <= 0 {
            return None;
        }
        if self.dims != (w, h) || self.surface.is_none() {
            self.surface = ImageSurface::create(Format::ARgb32, w, h).ok();
            self.dims = (w, h);
            self.dirty = true;
        }
        if self.dirty {
            if let Some(surf) = self.surface.as_ref() {
                if let Ok(cr) = Context::new(surf) {
                    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
                    cr.set_operator(Operator::Source);
                    let _ = cr.paint();
                    cr.set_operator(Operator::Over);
                    draw_fn(&cr);
                    self.dirty = false;
                }
            }
        }
        self.surface.as_ref()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn blit_dock_frame<F>(
        &mut self,
        cr: &Context,
        w: i32,
        h: i32,
        prog: f64,
        handoff: bool,
        edge: DockEdge,
        draw_fn: F,
    ) where
        F: FnOnce(&Context),
    {
        let _ = cr.save();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
        cr.set_operator(Operator::Source);
        let _ = cr.paint();
        cr.set_operator(Operator::Over);
        let _ = cr.restore();

        if handoff {
            let alpha = smoothstep(prog);
            if alpha <= 0.002 {
                return;
            }
            if let Some(surf) = self.ensure_rendered(w, h, draw_fn) {
                let _ = cr.set_source_surface(surf, 0.0, 0.0);
                let _ = cr.paint_with_alpha(alpha);
            }
        } else if let Some(surf) = self.ensure_rendered(w, h, draw_fn) {
            let (tx, ty) = slide_translation(edge, prog, w as f64, h as f64);
            let _ = cr.set_source_surface(surf, tx.round(), ty.round());
            let _ = cr.paint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_across_slide_frames_and_invalidates_on_dirty_or_resize() {
        let mut cache = DockSurfaceCache::new();
        let target = ImageSurface::create(Format::ARgb32, 120, 200).unwrap();
        let cr = Context::new(&target).unwrap();

        let mut renders = 0usize;
        for prog in [0.0, 0.25, 0.6, 1.0] {
            cache.blit_dock_frame(&cr, 120, 200, prog, false, DockEdge::Right, |off| {
                renders += 1;
                off.set_source_rgba(0.2, 0.4, 0.6, 0.9);
                off.rectangle(0.0, 0.0, 120.0, 200.0);
                let _ = off.fill();
            });
        }
        assert_eq!(renders, 1);

        cache.mark_dirty();
        cache.blit_dock_frame(&cr, 120, 200, 1.0, false, DockEdge::Right, |_| {
            renders += 1;
        });
        assert_eq!(renders, 2);

        cache.blit_dock_frame(&cr, 140, 200, 1.0, false, DockEdge::Right, |_| {
            renders += 1;
        });
        assert_eq!(renders, 3);
    }
}

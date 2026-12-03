//! Dock layout, the magnify animation and drawing. Sizes are in device-independent pixels (DIPs)
//! and multiplied by the display scale only when drawing.

use std::collections::HashSet;

use resvg::tiny_skia::Transform;

use super::Dock;
use super::items::{Item, Slot, Source};
use crate::draw::{self, Panel};
use crate::platform::icons;

/// Window width: the dock plus room to grow. The window itself is mostly transparent.
pub const WINDOW_W: f32 = 2000.0;
const REACH: f32 = 150.0;
const ITEM_MARGIN: f32 = 3.0;
const PANEL_PAD: f32 = 12.0;
pub const BOTTOM_GAP: f32 = 10.0;
const ROW_PAD_BOTTOM: f32 = 12.0;
const SEPARATOR_W: f32 = 20.0;

impl Dock {
    pub(super) fn icon_size(&self) -> f32 {
        self.theme.dock.icon_size
    }

    pub(super) fn panel_height(&self) -> f32 {
        self.icon_size() + 24.0
    }

    /// Tall enough for magnified icons and their tooltips.
    pub(super) fn window_height(&self) -> f32 {
        self.panel_height() + BOTTOM_GAP + self.icon_size() * (self.theme.dock.magnify - 1.0) + 60.0
    }

    fn slot_width(&self, slot: &Slot) -> f32 {
        match slot {
            Slot::Separator => SEPARATOR_W,
            Slot::Item(item) => self.icon_size() * item.scale + ITEM_MARGIN * 2.0,
        }
    }

    pub(super) fn panel(&self) -> Panel {
        let width = self.slots.iter().map(|s| self.slot_width(s)).sum::<f32>() + PANEL_PAD * 2.0;
        Panel {
            x: (WINDOW_W - width) / 2.0,
            y: self.window_height() - BOTTOM_GAP - self.panel_height(),
            w: width,
            h: self.panel_height(),
            r: self.theme.dock.radius,
        }
    }

    /// Left edge of every slot.
    fn slot_x(&self) -> Vec<f32> {
        let mut x = self.panel().x + PANEL_PAD;
        self.slots
            .iter()
            .map(|s| {
                let at = x;
                x += self.slot_width(s);
                at
            })
            .collect()
    }

    pub(super) fn item_at(&self, mx: f32, my: f32) -> Option<usize> {
        let panel = self.panel();
        let xs = self.slot_x();
        self.slots.iter().enumerate().find_map(|(i, slot)| {
            let Slot::Item(item) = slot else { return None };
            let top = panel.y + panel.h - ROW_PAD_BOTTOM - self.icon_size() * item.scale - 4.0;
            let inside = mx >= xs[i] && mx < xs[i] + self.slot_width(slot) && my >= top && my <= panel.y + panel.h;
            inside.then_some(i)
        })
    }

    /// Centres of the pinned items, for drag-to-reorder.
    pub(super) fn pin_centres(&self) -> Vec<f32> {
        let xs = self.slot_x();
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match s {
                Slot::Item(item) if item.pin_id.is_some() => Some(xs[i] + self.slot_width(s) / 2.0),
                _ => None,
            })
            .collect()
    }

    /// One animation step. Returns true while anything is still moving.
    pub(super) fn animate(&mut self) -> bool {
        let xs = self.slot_x();
        let widths: Vec<f32> = self.slots.iter().map(|s| self.slot_width(s)).collect();
        let magnify = self.theme.dock.magnify;
        let pointer = self.pointer.filter(|_| !self.is_dragging());
        let mut moving = false;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Slot::Item(item) = slot else { continue };
            let target = pointer.map_or(1.0, |(mx, _)| {
                let d = (mx - (xs[i] + widths[i] / 2.0)).abs();
                if d < REACH { 1.0 + (magnify - 1.0) * (d / REACH * std::f32::consts::FRAC_PI_2).cos() } else { 1.0 }
            });
            let diff = target - item.scale;
            if diff.abs() > 0.002 {
                item.scale += diff * 0.35;
                moving = true;
            } else {
                item.scale = target;
            }
            if let Some(started) = item.bounce {
                if started.elapsed().as_secs_f32() > 5.0 {
                    item.bounce = None;
                } else {
                    moving = true;
                }
            }
        }
        moving
    }

    /// Render any icons not in the cache yet, and drop the ones no longer shown.
    pub(super) fn refresh_icons(&mut self) {
        let wanted: HashSet<String> = self.items().map(|i| i.icon_key.clone()).collect();
        self.icons.retain(|k, _| wanted.contains(k));
        let px = (self.icon_size() * self.theme.dock.magnify * self.scale).ceil() as u32 + 4;
        let missing: Vec<Item> = self.items().filter(|i| !self.icons.contains_key(&i.icon_key)).cloned().collect();
        for item in missing {
            let image = match &item.source {
                Source::Svg(svg) => self.svg.square(svg, px),
                Source::File(path) => icons::file_icon(path)
                    .and_then(|img| draw::image_to_pixmap(&img))
                    .and_then(|p| draw::fit_square(&p, px)),
                Source::Program(exe) => icons::program_icon(exe)
                    .and_then(|img| draw::image_to_pixmap(&img))
                    .and_then(|p| draw::fit_square(&p, px)),
            };
            if let Some(image) = image {
                let shadow = draw::shadow_of(&image, (image.width() as usize / 40).max(1), 0.32, self.theme.style.ink);
                self.icons.insert(item.icon_key.clone(), (image, shadow));
            }
        }
    }

    pub(super) fn paint(&mut self) {
        if self.hidden {
            return;
        }
        let s = self.scale;
        let style = self.theme.style.clone();
        let panel = self.panel();
        draw::clear(&mut self.surface.pm);

        let shadow_key = (panel.x.round() as i32, panel.w.round() as i32);
        if self.shadow.as_ref().is_none_or(|(k, _)| *k != shadow_key) {
            self.shadow = draw::panel_shadow(self.surface.pm.width(), self.surface.pm.height(), &panel, s, &style)
                .map(|p| (shadow_key, p));
        }
        if let Some((_, shadow)) = &self.shadow {
            self.surface.pm.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);
        }
        draw::draw_panel(&mut self.surface.pm, &panel, s, self.surface.frost.as_ref(), &style);

        let xs = self.slot_x();
        let baseline = panel.y + panel.h - ROW_PAD_BOTTOM;
        let hovered = self.pointer.and_then(|(mx, my)| self.item_at(mx, my)).filter(|_| !self.is_dragging());
        let mut tooltip = None;
        for (i, slot) in self.slots.iter().enumerate() {
            let item = match slot {
                Slot::Separator => {
                    let x = xs[i] + SEPARATOR_W / 2.0;
                    draw::draw_sep(&mut self.surface.pm, x, panel.y + 12.0, panel.y + panel.h - 14.0, s, style.ink);
                    continue;
                }
                Slot::Item(item) => item,
            };
            let size = self.icon_size() * item.scale;
            let x = xs[i] + ITEM_MARGIN;
            let mut y = baseline - size;
            if let Some(started) = item.bounce {
                y -= 22.0 * ((started.elapsed().as_secs_f32() / 0.62).fract() * std::f32::consts::PI).sin();
            }
            if let Some((icon, shadow)) = self.icons.get(&item.icon_key) {
                draw::draw_icon(&mut self.surface.pm, icon, shadow, x, y, size, s);
            }
            let active = item.windows.iter().any(|w| w.id == self.snapshot.foreground);
            draw::draw_dots(
                &mut self.surface.pm,
                x + size / 2.0,
                baseline + 3.0,
                item.windows.len().min(3),
                active,
                s,
                &style,
            );
            if hovered == Some(i) {
                tooltip = Some((item.name.clone(), x + size / 2.0, y));
            }
        }

        if let Some((name, cx, top)) = tooltip {
            if !self.tooltips.contains_key(&name) {
                if self.tooltips.len() > 64 {
                    self.tooltips.clear();
                }
                let font = self.theme.vars.get("font.ui").cloned().unwrap_or_default();
                if let Some(t) = draw::tooltip(&self.svg, &name, s, &style, &font) {
                    self.tooltips.insert(name.clone(), t);
                }
            }
            if let Some(t) = self.tooltips.get(&name) {
                let x = (cx * s - t.width() as f32 / 2.0).round() as i32;
                let y = ((top - 16.0) * s - t.height() as f32).round() as i32;
                self.surface.pm.draw_pixmap(x, y, t.as_ref(), &Default::default(), Transform::identity(), None);
            }
        }
        self.surface.present();
    }
}

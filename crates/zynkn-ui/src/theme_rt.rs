//! Single-thread UI runtime palette helpers so Settings, System, Flagship views, and Popups
//! synchronize 100% live across all 6 themes (including Daylight light mode) without white-on-white
//! hardcoded colors.

use std::cell::Cell;
use zynkn_core::{ThemePalette, ThemePreset};

thread_local! {
    static ACTIVE_PAL: Cell<ThemePalette> = Cell::new(ThemePreset::MidnightCosmic.palette());
}

#[inline]
pub(crate) fn set_active_palette(pal: ThemePalette) {
    ACTIVE_PAL.with(|c| c.set(pal));
}

#[inline]
pub(crate) fn active_palette() -> ThemePalette {
    ACTIVE_PAL.with(Cell::get)
}

#[inline]
pub(crate) fn bg_root() -> u32 {
    active_palette().bg_root
}

#[inline]
pub(crate) fn bg_tab_strip() -> u32 {
    active_palette().bg_tab_strip
}

#[inline]
pub(crate) fn bg_panel() -> u32 {
    active_palette().bg_panel
}

#[inline]
pub(crate) fn bg_pill() -> u32 {
    active_palette().bg_pill
}

#[inline]
pub(crate) fn bg_pill_hover() -> u32 {
    active_palette().bg_pill_hover
}

#[inline]
pub(crate) fn border_subtle() -> u32 {
    active_palette().border_subtle
}

#[inline]
pub(crate) fn border_strong() -> u32 {
    active_palette().border_strong
}

#[inline]
pub(crate) fn text_primary() -> u32 {
    active_palette().text_primary
}

#[inline]
pub(crate) fn text_muted() -> u32 {
    active_palette().text_muted
}

#[inline]
pub(crate) fn text_dim() -> u32 {
    active_palette().text_dim
}

#[inline]
pub(crate) fn is_light() -> bool {
    active_palette().is_light
}

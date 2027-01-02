//! Full ZynkN-styled detached browser window (`GPUI` + shared `CefEngine` child HWND).
//! Used when dragging a tab out of the main tab strip so torn-off tabs look 100% native
//! instead of opening a bare Win32 Chromium popup window.

use crate::icons;
use crate::{
    ADDRESS_BAR_HEIGHT, APP_ICON_PNG, BG_ADDRESS_BAR, BG_PILL, BG_PILL_HOVER, BG_ROOT,
    BG_TAB_STRIP, BORDER_SUBTLE, OMNIBOX_FONT_SIZE, TAB_STRIP_HEIGHT, TEXT_DIM, TEXT_MUTED,
    TEXT_PRIMARY, extract_domain, favicon_element, window_control_btn,
};
use gpui::{
    Context, FocusHandle, FontWeight, Image, ImageFormat, ImageSource, KeyDownEvent, MouseButton,
    Window, div, img, prelude::*, px, rgb, rgba,
};
use raw_window_handle::HasWindowHandle;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;
use zynkn_core::{PageThemeMode, TabId, normalize_omnibox_input};
use zynkn_engine::{DetachedBrowser, DetachedLauncher};
use zynkn_engine::{
    EngineEvent, NativeParentHandle, SurfaceBounds, apply_window_icon_png,
    begin_native_window_drag, focus_host_window, toggle_native_maximize,
};

pub struct DetachedBrowserWindow {
    launcher: DetachedLauncher,
    browser: Option<DetachedBrowser>,
    rx: Option<Receiver<EngineEvent>>,
    tab_id: TabId,
    url: String,
    title: String,
    is_loading: bool,
    can_back: bool,
    can_fwd: bool,
    theme_mode: PageThemeMode,
    accent: u32,
    favicon: Option<Arc<Image>>,
    app_icon: Arc<Image>,
    parent_hwnd: Option<NativeParentHandle>,
    icon_applied: bool,
    mini_player: bool,
    muted: bool,
    last_bounds: SurfaceBounds,
    omnibox_editing: bool,
    omnibox_text: String,
    omnibox_focus: FocusHandle,
}

impl DetachedBrowserWindow {
    pub fn new(
        launcher: DetachedLauncher,
        tab_id: TabId,
        url: String,
        title: String,
        accent: u32,
        app_icon: Arc<Image>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_inner(launcher, tab_id, url, title, accent, app_icon, false, cx)
    }

    pub fn new_mini_player(
        launcher: DetachedLauncher,
        tab_id: TabId,
        url: String,
        title: String,
        accent: u32,
        app_icon: Arc<Image>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_inner(launcher, tab_id, url, title, accent, app_icon, true, cx)
    }

    fn new_inner(
        launcher: DetachedLauncher,
        tab_id: TabId,
        url: String,
        title: String,
        accent: u32,
        app_icon: Arc<Image>,
        mini_player: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_text = url.clone();
        Self {
            launcher,
            browser: None,
            rx: None,
            tab_id,
            url,
            title,
            is_loading: true,
            can_back: false,
            can_fwd: false,
            theme_mode: PageThemeMode::Auto,
            accent,
            favicon: None,
            app_icon,
            parent_hwnd: None,
            icon_applied: false,
            mini_player,
            muted: false,
            last_bounds: SurfaceBounds::new(0, 0, 1, 1),
            omnibox_editing: false,
            omnibox_text: initial_text,
            omnibox_focus: cx.focus_handle(),
        }
    }

    pub fn close_browser(&mut self) {
        if let Some(b) = self.browser.take() {
            b.close();
        }
        self.rx = None;
    }

    fn drain_events(&mut self) -> bool {
        let Some(ref rx) = self.rx else {
            return false;
        };
        let mut changed = false;
        while let Ok(ev) = rx.try_recv() {
            changed = true;
            match ev {
                EngineEvent::TitleChanged { title, .. } => {
                    if !title.trim().is_empty() {
                        self.title = title;
                    }
                }
                EngineEvent::AddressChanged { url, .. } => {
                    self.url = url.clone();
                    if !self.omnibox_editing {
                        self.omnibox_text = url;
                    }
                }
                EngineEvent::LoadingStateChanged {
                    is_loading,
                    can_go_back,
                    can_go_forward,
                    ..
                } => {
                    self.is_loading = is_loading;
                    self.can_back = can_go_back;
                    self.can_fwd = can_go_forward;
                }
                EngineEvent::FaviconReady { png_bytes, .. } => {
                    self.favicon = Some(Arc::new(Image::from_bytes(ImageFormat::Png, png_bytes)));
                }
                EngineEvent::BrowserFocused { .. } => {
                    self.omnibox_editing = false;
                    self.omnibox_text = self.url.clone();
                }
                _ => {}
            }
        }
        changed
    }

    fn ensure_attached(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.parent_hwnd.is_none() {
            if let Ok(wh) = HasWindowHandle::window_handle(window) {
                self.parent_hwnd = NativeParentHandle::from_raw(wh.as_raw());
            }
        }
        let Some(parent) = self.parent_hwnd else {
            return;
        };
        if !self.icon_applied {
            self.icon_applied = true;
            apply_window_icon_png(parent, APP_ICON_PNG);
            if self.mini_player {
                zynkn_engine::set_window_always_on_top(parent, true);
            }
        }

        let scale = window.scale_factor();
        let vp = window.viewport_size();
        let chrome_h = if self.mini_player {
            28.0
        } else {
            TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT
        };
        let bounds = SurfaceBounds::new(
            0,
            (chrome_h * scale).round() as i32,
            (f32::from(vp.width) * scale).round().max(1.0) as i32,
            ((f32::from(vp.height) - chrome_h).max(1.0) * scale).round().max(1.0) as i32,
        );

        if self.browser.is_none() {
            let (b, rx) = self
                .launcher
                .attach(self.tab_id, parent, bounds, &self.url);
            self.browser = Some(b);
            self.rx = Some(rx);
            self.last_bounds = bounds;

            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let ok = this
                    .update(cx, |w, cx| {
                        if w.drain_events() {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            })
            .detach();
        } else if self.last_bounds != bounds {
            self.last_bounds = bounds;
            if let Some(ref b) = self.browser {
                b.resize(bounds);
            }
        }
    }

    fn handle_omnibox_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        match key {
            "enter" => {
                let target = normalize_omnibox_input(&self.omnibox_text);
                self.url = target.clone();
                self.omnibox_text = target.clone();
                self.omnibox_editing = false;
                if let Some(ref b) = self.browser {
                    b.navigate(&target);
                    b.set_focus(true);
                }
                cx.notify();
            }
            "escape" => {
                self.omnibox_editing = false;
                self.omnibox_text = self.url.clone();
                if let Some(ref b) = self.browser {
                    b.set_focus(true);
                }
                cx.notify();
            }
            "backspace" => {
                self.omnibox_text.pop();
                cx.notify();
            }
            "space" if !ctrl && !event.keystroke.modifiers.alt => {
                self.omnibox_text.push(' ');
                cx.notify();
            }
            _ if ctrl && key.eq_ignore_ascii_case("v") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.omnibox_text
                        .push_str(&text.replace(['\r', '\n'], ""));
                    cx.notify();
                }
            }
            _ if ctrl && key.eq_ignore_ascii_case("a") => {
                self.omnibox_text.clear();
                cx.notify();
            }
            _ if !ctrl && !event.keystroke.modifiers.alt => {
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                        self.omnibox_text.push_str(ch);
                        cx.notify();
                    }
                } else if key.chars().count() == 1 {
                    self.omnibox_text.push_str(key);
                    cx.notify();
                }
            }
            _ => {}
        }
    }
}

impl Render for DetachedBrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_attached(window, cx);
        let accent = self.accent;
        let is_max = window.is_maximized();
        let domain = extract_domain(&self.url);
        let icon_img = self.app_icon.clone();
        let fav = self.favicon.clone();
        let fav_addr = self.favicon.clone();

        let top_bar = div()
            .h(px(TAB_STRIP_HEIGHT))
            .w_full()
            .bg(rgb(BG_TAB_STRIP))
            .pl(px(8.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                img(ImageSource::Image(icon_img))
                    .w(px(20.0))
                    .h(px(20.0))
                    .rounded(px(6.0))
                    .flex_shrink_0(),
            )
            .child(
                div()
                    .h(px(28.0))
                    .max_w(px(280.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(BG_PILL))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .overflow_hidden()
                    .child(favicon_element(fav, 13.0, accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(self.title.clone()),
                    ),
            )
            .child(
                div()
                    .id("det-drag-bar")
                    .flex_1()
                    .h_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &gpui::MouseDownEvent, window, _| {
                            if let Some(hwnd) = this.parent_hwnd {
                                if ev.click_count == 2 {
                                    toggle_native_maximize(hwnd);
                                } else {
                                    begin_native_window_drag(hwnd);
                                }
                            } else if ev.click_count == 2 {
                                window.zoom_window();
                            } else {
                                window.start_window_move();
                            }
                        }),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .child(
                        window_control_btn("det-min", icons::WIN_MIN, false).on_click(
                            |_, window, _| {
                                window.minimize_window();
                            },
                        ),
                    )
                    .child(
                        window_control_btn(
                            "det-max",
                            if is_max {
                                icons::WIN_RESTORE
                            } else {
                                icons::WIN_MAX
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, _| {
                            if let Some(hwnd) = this.parent_hwnd {
                                toggle_native_maximize(hwnd);
                            } else {
                                window.zoom_window();
                            }
                        })),
                    )
                    .child(
                        window_control_btn("det-close", icons::WIN_CLOSE, true).on_click(
                            cx.listener(|this, _, window, _| {
                                this.close_browser();
                                window.remove_window();
                            }),
                        ),
                    ),
            );

        let nav_btn = |id: &'static str, ico: &'static [u8], enabled: bool| {
            div()
                .id(id)
                .flex_shrink_0()
                .w(px(28.0))
                .h(px(26.0))
                .rounded(px(7.0))
                .when(enabled, |el| el.hover(|s| s.bg(rgb(BG_PILL_HOVER))).cursor_pointer())
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(
                    ico,
                    14.5,
                    if enabled { TEXT_MUTED } else { TEXT_DIM },
                ))
        };

        let addr_bar = div()
            .h(px(ADDRESS_BAR_HEIGHT))
            .w_full()
            .bg(rgb(BG_ADDRESS_BAR))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                nav_btn("det-back", icons::CHEVRON_LEFT, self.can_back).on_click(cx.listener(
                    |this, _, _, _| {
                        if let Some(ref b) = this.browser {
                            b.go_back();
                        }
                    },
                )),
            )
            .child(
                nav_btn("det-fwd", icons::CHEVRON_RIGHT, self.can_fwd).on_click(cx.listener(
                    |this, _, _, _| {
                        if let Some(ref b) = this.browser {
                            b.go_forward();
                        }
                    },
                )),
            )
            .child(
                nav_btn(
                    "det-reload",
                    if self.is_loading {
                        icons::CLOSE_X
                    } else {
                        icons::REFRESH
                    },
                    true,
                )
                .on_click(cx.listener(|this, _, _, _| {
                    if let Some(ref b) = this.browser {
                        if this.is_loading {
                            b.stop();
                        } else {
                            b.reload();
                        }
                    }
                })),
            )
            .child(
                div()
                    .id("det-omnibox")
                    .track_focus(&self.omnibox_focus)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            if let Some(ref b) = this.browser {
                                b.set_focus(false);
                            }
                            if let Some(p) = this.parent_hwnd {
                                focus_host_window(p);
                            }
                            window.focus(&this.omnibox_focus, cx);
                            if !this.omnibox_editing {
                                this.omnibox_editing = true;
                                this.omnibox_text = this.url.clone();
                                cx.notify();
                            }
                        }),
                    )
                    .on_key_down(cx.listener(Self::handle_omnibox_key))
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(if self.omnibox_editing {
                        rgb(BG_PILL)
                    } else {
                        rgba(0xFFFFFF08)
                    })
                    .border_1()
                    .border_color(if self.omnibox_editing {
                        rgb(accent)
                    } else {
                        rgba(0x00000000)
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .overflow_hidden()
                    .cursor_text()
                    .child(favicon_element(fav_addr, 13.0, accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_size(px(OMNIBOX_FONT_SIZE))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(if self.omnibox_editing {
                                format!("{}|", self.omnibox_text)
                            } else {
                                domain
                            }),
                    ),
            )
            .child(
                div()
                    .id("det-theme")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.theme_mode = this.theme_mode.next();
                        if let Some(ref b) = this.browser {
                            b.set_theme(this.theme_mode);
                        }
                        cx.notify();
                    }))
                    .w(px(28.0))
                    .h(px(26.0))
                    .rounded(px(7.0))
                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(icons::icon(
                        match self.theme_mode {
                            PageThemeMode::Auto => icons::CONTRAST,
                            PageThemeMode::Dark => icons::MOON,
                            PageThemeMode::Light => icons::SUN,
                        },
                        13.5,
                        if self.theme_mode == PageThemeMode::Auto {
                            TEXT_MUTED
                        } else {
                            accent
                        },
                    )),
            )
            .child(
                div()
                    .id("det-devtools")
                    .on_click(cx.listener(|this, _, _, _| {
                        if let Some(ref b) = this.browser {
                            b.toggle_dev_tools();
                        }
                    }))
                    .w(px(28.0))
                    .h(px(26.0))
                    .rounded(px(7.0))
                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(icons::icon(icons::CODE_DEVTOOLS, 13.5, TEXT_MUTED)),
            );

        if self.mini_player {
            let fav_mini = self.favicon.clone();
            let is_muted = self.muted;
            let bar = div()
                .h(px(28.0))
                .w_full()
                .bg(rgb(BG_TAB_STRIP))
                .pl(px(8.0))
                .pr(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(favicon_element(fav_mini, 12.0, accent))
                .child(
                    div()
                        .id("mini-drag")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, _| {
                                if let Some(hwnd) = this.parent_hwnd {
                                    begin_native_window_drag(hwnd);
                                } else {
                                    window.start_window_move();
                                }
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(self.title.clone()),
                        ),
                )
                .child(
                    div()
                        .id("mini-mute")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.muted = !this.muted;
                            if let Some(ref b) = this.browser {
                                b.set_muted(this.muted);
                            }
                            cx.notify();
                        }))
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded(px(6.0))
                        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .child(icons::icon(
                            if is_muted { icons::VOLUME_OFF } else { icons::VOLUME_ON },
                            12.0,
                            if is_muted { 0xF87171 } else { TEXT_MUTED },
                        )),
                )
                .child(
                    window_control_btn("mini-close", icons::WIN_CLOSE, true).on_click(
                        cx.listener(|this, _, window, _| {
                            this.close_browser();
                            window.remove_window();
                        }),
                    ),
                );
            return div()
                .size_full()
                .bg(rgb(BG_ROOT))
                .flex()
                .flex_col()
                .child(bar)
                .child(div().flex_1().w_full().bg(rgb(BG_ROOT)))
                .into_any_element();
        }

        div()
            .size_full()
            .bg(rgb(BG_ROOT))
            .flex()
            .flex_col()
            .child(top_bar)
            .child(addr_bar)
            .child(div().flex_1().w_full().bg(rgb(BG_ROOT)))
            .into_any_element()
    }
}

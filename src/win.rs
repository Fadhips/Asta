use crate::{address, frequent};
use base64::{Engine, engine::general_purpose::STANDARD};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, Window, WindowBuilder},
};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_13, ICoreWebView2_19,
};
use windows_core::{BOOL, Interface};
use wry::{
    NewWindowResponse, Rect, Theme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
    dpi::{LogicalPosition, LogicalSize},
};

enum Message {
    Command(String),
    Loaded,
    Title(usize, String),
    Open(String, bool),
    Visit(String),
}

struct Tab {
    id: usize,
    private: bool,
    title: String,
    view: Option<WebView>,
    visible: std::cell::Cell<bool>,
}

impl Tab {
    fn blank(id: usize, private: bool) -> Self {
        Self {
            id,
            private,
            title: "Tab baru".into(),
            view: None,
            visible: std::cell::Cell::new(true),
        }
    }
}

fn web_theme(dark: bool) -> Theme {
    if dark { Theme::Dark } else { Theme::Light }
}

fn page(
    window: &Window,
    profile: &mut WebContext,
    tab: &Tab,
    url: &str,
    events: EventLoopProxy<Message>,
    dark: bool,
) -> wry::Result<WebView> {
    let id = tab.id;
    let private = tab.private;
    let titles = events.clone();
    let popups = events.clone();
    let view = WebViewBuilder::new_with_web_context(profile)
        .with_theme(web_theme(dark))
        .with_incognito(private)
        .with_navigation_handler(|uri| uri.starts_with("https://") || uri.starts_with("http://"))
        .with_new_window_req_handler(move |uri, _| {
            if uri.starts_with("https://") || uri.starts_with("http://") {
                let _ = popups.send_event(Message::Open(uri, private));
            }
            NewWindowResponse::Deny
        })
        .with_document_title_changed_handler(move |title| {
            let _ = titles.send_event(Message::Title(id, title));
        })
        .with_on_page_load_handler(move |event, uri| {
            let msg = if !private && matches!(event, wry::PageLoadEvent::Finished) {
                Message::Visit(uri)
            } else {
                Message::Loaded
            };
            let _ = events.send_event(msg);
        })
        .build_as_child(window)?;
    // Older runtimes can fall back to a regular controller. Check before navigating.
    if private && !is_private(&view).unwrap_or(false) {
        return Err(std::io::Error::other("Perbarui WebView2 untuk menggunakan Incognito").into());
    }
    view.load_url(url)?;
    Ok(view)
}

fn is_private(view: &WebView) -> windows_core::Result<bool> {
    unsafe {
        let core: ICoreWebView2_13 = view.controller().CoreWebView2()?.cast()?;
        let mut enabled = BOOL::default();
        core.Profile()?.IsInPrivateModeEnabled(&mut enabled)?;
        Ok(enabled.as_bool())
    }
}

// Ask WebView2 to trim a hidden renderer without discarding its live document.
fn set_tab_visibility(tab: &Tab, active: bool) -> wry::Result<()> {
    let Some(view) = tab.view.as_ref() else {
        return Ok(());
    };
    if tab.visible.get() == active {
        return Ok(());
    }
    view.set_visible(active)?;
    tab.visible.set(active);
    unsafe {
        if let Ok(core) = view
            .controller()
            .CoreWebView2()
            .and_then(|core| core.cast::<ICoreWebView2_19>())
        {
            let level = if active {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    }
    Ok(())
}

fn layout(
    window: &Window,
    bar: &WebView,
    tabs: &[Tab],
    active: usize,
    changed: bool,
    visits: &frequent::Frequent,
) -> wry::Result<()> {
    let size = window.inner_size().to_logical::<u32>(window.scale_factor());
    let current = &tabs[active];
    let height = if current.view.is_some() {
        84
    } else {
        size.height.max(1)
    };
    bar.set_bounds(Rect {
        position: LogicalPosition::new(0, 0).into(),
        size: LogicalSize::new(size.width.max(1), height).into(),
    })?;
    for (index, tab) in tabs.iter().enumerate() {
        set_tab_visibility(tab, index == active)?;
    }
    let mut url = String::new();
    if let Some(view) = &current.view {
        view.set_bounds(Rect {
            position: LogicalPosition::new(0, height).into(),
            size: LogicalSize::new(size.width.max(1), size.height.saturating_sub(height).max(1))
                .into(),
        })?;
        url = view.url()?;
        if changed {
            view.focus()?;
        }
    } else if changed {
        bar.focus()?;
    }
    let titles: Vec<_> = tabs
        .iter()
        .map(|tab| {
            if tab.private {
                format!("◈ {}", tab.title)
            } else {
                tab.title.clone()
            }
        })
        .collect();
    let links: Vec<_> = if current.view.is_none() && !current.private {
        visits
            .top()
            .into_iter()
            .map(|url| (frequent::label(url), url))
            .collect()
    } else {
        vec![]
    };
    let data = serde_json::json!([
        titles,
        active,
        url,
        changed,
        current.view.is_none(),
        current.private,
        links
    ]);
    bar.evaluate_script(&format!("window.update?.(...{data})"))?;
    window.set_title(&format!(
        "Asta · {}{}",
        if current.private { "Incognito · " } else { "" },
        current.title
    ));
    Ok(())
}

pub fn run() {
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = events.create_proxy();
    let mut decoder = png::Decoder::new(&include_bytes!("../assets/asta.png")[..])
        .read_info()
        .unwrap();
    let mut pixels = vec![0; decoder.output_buffer_size()];
    let info = decoder.next_frame(&mut pixels).unwrap();
    let icon = Icon::from_rgba(pixels, info.width, info.height).unwrap();
    let window = WindowBuilder::new()
        .with_title("Asta")
        .with_window_icon(Some(icon))
        .with_min_inner_size(tao::dpi::LogicalSize::new(380, 300))
        .with_inner_size(tao::dpi::LogicalSize::new(1000, 680))
        .build(&events)
        .unwrap();
    let path =
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Asta/Profile");
    let mut profile = WebContext::new(Some(path));
    let mut dark = crate::theme::dark();
    let html = include_str!("toolbar.html")
        .replace(
            "ASTA_ICON",
            &STANDARD.encode(include_bytes!("../assets/asta.png")),
        )
        .replace("ASTA_THEME", if dark { "night" } else { "day" })
        .replace(
            "ASTA_DAY",
            &STANDARD.encode(include_bytes!("../assets/day.jpg")),
        )
        .replace(
            "ASTA_NIGHT",
            &STANDARD.encode(include_bytes!("../assets/night.jpg")),
        );
    let commands = proxy.clone();
    let ready = proxy.clone();
    // Only the bundled toolbar can issue browser commands.
    let bar = WebViewBuilder::new_with_web_context(&mut profile)
        .with_theme(web_theme(dark))
        .with_html(html)
        .with_navigation_handler(|url| url == "about:blank")
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            let _ = commands.send_event(Message::Command(request.into_body()));
        })
        .with_on_page_load_handler(move |_, _| {
            let _ = ready.send_event(Message::Loaded);
        })
        .build_as_child(&window)
        .expect("Asta membutuhkan Microsoft Edge WebView2 Runtime");
    let mut visits = frequent::Frequent::load();
    let mut tabs = vec![Tab::blank(0, false)];
    let mut next_id = 1;
    let mut active = 0;
    // Defer creation until the event loop is running. Never treat arguments as IPC commands.
    let mut startup = std::env::args_os()
        .skip(1)
        .filter_map(|arg| arg.into_string().ok())
        .filter(|arg| arg.starts_with("http://") || arg.starts_with("https://"))
        .filter_map(|arg| address::destination(&arg).ok().flatten())
        .take(32);
    if let Some(first) = startup.next() {
        let _ = proxy.send_event(Message::Command(format!("go {first}")));
        for url in startup {
            let _ = proxy.send_event(Message::Open(url, false));
        }
    }
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let mut changed = false;
        let mut target = None;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *flow = ControlFlow::Exit;
                return;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            }
            | Event::UserEvent(Message::Loaded) => {}
            Event::UserEvent(Message::Visit(uri)) => {
                if let Err(e) = visits.record(&uri) {
                    eprintln!("Riwayat gagal disimpan: {e}");
                }
            }
            Event::UserEvent(Message::Title(id, title)) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.title = title;
                }
            }
            Event::UserEvent(message) => {
                let command = match message {
                    Message::Command(command) => command,
                    Message::Open(url, private) => {
                        target = Some(url);
                        if private { "private" } else { "new" }.into()
                    }
                    _ => return,
                };
                let (action, value) = command.split_once(' ').unwrap_or((&command, ""));
                match action {
                    "new" | "private" => {
                        tabs.push(Tab::blank(next_id, action == "private"));
                        next_id += 1;
                        active = tabs.len() - 1;
                        changed = true;
                    }
                    "close" => {
                        let Ok(index) = value.parse::<usize>() else {
                            return;
                        };
                        if index >= tabs.len() {
                            return;
                        }
                        tabs.remove(index);
                        changed = index == active;
                        if index < active {
                            active -= 1;
                        }
                        if tabs.is_empty() {
                            *flow = ControlFlow::Exit;
                            return;
                        }
                        active = active.min(tabs.len() - 1);
                    }
                    "theme" => {
                        dark = value == "night";
                        crate::theme::save(dark);
                        let _ = bar.set_theme(web_theme(dark));
                        for view in tabs.iter().filter_map(|tab| tab.view.as_ref()) {
                            let _ = view.set_theme(web_theme(dark));
                        }
                        return;
                    }
                    "select" => {
                        if let Ok(index) = value.parse::<usize>()
                            && index < tabs.len()
                            && index != active
                        {
                            active = index;
                            changed = true;
                        }
                    }
                    "go" => match address::destination(value) {
                        Ok(url) => target = url,
                        Err(reason) => {
                            window.set_title(reason);
                            return;
                        }
                    },
                    _ => {
                        if let Some(view) = &tabs[active].view {
                            let _ = match action {
                                "back" => view.evaluate_script("history.back()"),
                                "forward" => view.evaluate_script("history.forward()"),
                                "reload" => view.reload(),
                                _ => return,
                            };
                        }
                    }
                }
            }
            _ => return,
        }
        if let Some(url) = target {
            let tab = &mut tabs[active];
            let result = if let Some(view) = &tab.view {
                view.load_url(&url)
            } else {
                page(&window, &mut profile, tab, &url, proxy.clone(), dark)
                    .map(|view| tab.view = Some(view))
            };
            if let Err(error) = result {
                window.set_title(&format!("Asta · {error}"));
                return;
            }
            changed = true;
        }
        if let Err(error) = layout(&window, &bar, &tabs, active, changed, &visits) {
            window.set_title(&format!("Asta · {error}"));
        }
    });
}

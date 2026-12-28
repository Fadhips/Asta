use crate::ffi::*;
use crate::{address, frequent};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_int};
use std::ptr::null_mut;

const HORIZONTAL: c_int = 0;
const VERTICAL: c_int = 1;
const CENTER: c_int = 3;

#[derive(Clone, Copy)]
struct Tab {
    page: Object,
    home: Object,
    picture: Object,
    search: Object,
    shortcuts: [Object; 3],
    private: bool,
    frequent_box: Object,
    frequent_buttons: [Object; 3],
    label: Object,
    close: Object,
    view: Object,
    protected: bool,
    restoring: bool,
}

struct SavedPage {
    state: Object,
    uri: CString,
}

impl Drop for SavedPage {
    fn drop(&mut self) {
        unsafe { webkit_web_view_session_state_unref(self.state) };
    }
}

#[derive(Clone, Copy)]
struct Window {
    widget: Object,
    toolbar: Object,
    theme_button: Object,
    notebook: Object,
    entry: Object,
    reload: Object,
    back: Object,
    forward: Object,
}

#[derive(Default)]
struct App {
    window: Cell<Option<Window>>,
    tabs: RefCell<Vec<Tab>>,
    session: Cell<Object>,
    private_session: Cell<Object>,
    visits: RefCell<frequent::Frequent>,
    dark: Cell<bool>,
    sleeping: RefCell<HashMap<Object, SavedPage>>,
    trim_source: Cell<u32>,
}

impl App {
    // GTK signals run on the UI thread. Copy widget pointers out of Rust cells
    // before calling GTK, because GTK can synchronously emit another signal.
    fn active_tab(&self) -> Option<Tab> {
        let window = self.window.get()?;
        unsafe {
            let index = gtk_notebook_get_current_page(window.notebook);
            if index < 0 {
                return None;
            }
            self.tab_for_page(gtk_notebook_get_nth_page(window.notebook, index))
        }
    }

    fn tab_for_page(&self, page: Object) -> Option<Tab> {
        self.tabs
            .borrow()
            .iter()
            .copied()
            .find(|tab| tab.page == page)
    }

    fn schedule_trim(&self) {
        if self.trim_source.get() == 0 && self.tabs.borrow().len() > 2 {
            // Let WebKit finish emitting signals before dropping a background view.
            let id =
                unsafe { g_timeout_add(500, trim_tabs, (self as *const Self).cast_mut().cast()) };
            self.trim_source.set(id);
        }
    }

    fn trim(&self) {
        let Some(active) = self.active_tab() else {
            return;
        };
        // Keep two-way switching instant with just two documents. With more,
        // prefer the most recently selected web page, even on a blank tab.
        let documents = self
            .tabs
            .borrow()
            .iter()
            .filter(|tab| tab.home.is_null())
            .count();
        if documents <= 2 {
            return;
        }
        let candidates: Vec<_> = self
            .tabs
            .borrow()
            .iter()
            .rev()
            .filter(|tab| !tab.view.is_null())
            .skip(1)
            .filter(|tab| tab.page != active.page && !tab.protected && !tab.restoring)
            .copied()
            .collect();
        for tab in candidates {
            unsafe {
                let view = tab.view;
                if webkit_web_view_is_loading(view) != 0
                    || webkit_web_view_is_playing_audio(view) != 0
                    || webkit_web_view_get_camera_capture_state(view) != 0
                    || webkit_web_view_get_microphone_capture_state(view) != 0
                    || webkit_web_view_get_display_capture_state(view) != 0
                {
                    continue;
                }
                let list = webkit_web_view_get_back_forward_list(view);
                let uri = webkit_web_view_get_uri(view);
                if uri.is_null() || webkit_back_forward_list_get_current_item(list).is_null() {
                    continue;
                }
                let uri = CStr::from_ptr(uri);
                if !uri.to_bytes().starts_with(b"https://")
                    && !uri.to_bytes().starts_with(b"http://")
                {
                    continue;
                }
                let state = webkit_web_view_get_session_state(view);
                if state.is_null() {
                    continue;
                }
                let saved = SavedPage {
                    state,
                    uri: uri.to_owned(),
                };
                {
                    let mut tabs = self.tabs.borrow_mut();
                    let Some(item) = tabs.iter_mut().find(|item| item.view == view) else {
                        continue;
                    };
                    item.view = null_mut();
                }
                self.sleeping.borrow_mut().insert(tab.page, saved);
                gtk_widget_add_css_class(tab.label, c"sleeping".as_ptr());
                gtk_widget_set_tooltip_text(
                    tab.label,
                    c"Tab tidur · Pilih untuk memuat kembali".as_ptr(),
                );
                gtk_box_remove(tab.page, view);
            }
        }
    }

    fn select_page(&self, page: Object) -> Option<Tab> {
        let mut tab = {
            let mut tabs = self.tabs.borrow_mut();
            let index = tabs.iter().position(|t| t.page == page)?;
            let current = tabs.remove(index);
            tabs.push(current);
            current
        };
        let saved = self.sleeping.borrow_mut().remove(&page);
        if let Some(saved) = saved {
            unsafe {
                gtk_widget_remove_css_class(tab.label, c"sleeping".as_ptr());
                gtk_widget_set_tooltip_text(tab.label, null_mut());
                tab.view = self.create_view(tab, null_mut());
                webkit_web_view_restore_session_state(tab.view, saved.state);
                let list = webkit_web_view_get_back_forward_list(tab.view);
                let current = webkit_back_forward_list_get_current_item(list);
                if current.is_null() {
                    webkit_web_view_load_uri(tab.view, saved.uri.as_ptr());
                } else {
                    webkit_web_view_go_to_back_forward_list_item(tab.view, current);
                }
            }
        }
        self.schedule_trim();
        Some(tab)
    }

    fn apply_theme(&self, dark: bool) {
        let Some(window) = self.window.get() else {
            return;
        };
        self.dark.set(dark);
        unsafe {
            g_object_set(
                gtk_settings_get_default(),
                c"gtk-application-prefer-dark-theme".as_ptr(),
                c_int::from(dark),
                std::ptr::null::<std::ffi::c_char>(),
            );
            let (icon, hint) = if dark {
                gtk_widget_add_css_class(window.widget, c"dark".as_ptr());
                (c"weather-clear-symbolic", c"Mode terang (Ctrl+Shift+D)")
            } else {
                gtk_widget_remove_css_class(window.widget, c"dark".as_ptr());
                (
                    c"weather-clear-night-symbolic",
                    c"Mode malam (Ctrl+Shift+D)",
                )
            };
            gtk_button_set_icon_name(window.theme_button, icon.as_ptr());
            gtk_widget_set_tooltip_text(window.theme_button, hint.as_ptr());
            gtk_accessible_update_property(window.theme_button, 4, hint.as_ptr(), -1i32);
            let tabs = self.tabs.borrow();
            let mut blank = tabs.iter().filter(|tab| !tab.home.is_null()).peekable();
            if blank.peek().is_some() {
                let texture = wallpaper(dark);
                for tab in blank {
                    gtk_picture_set_paintable(tab.picture, texture);
                }
                g_object_unref(texture);
            }
        }
    }

    fn refresh_frequent(&self, tab: Tab) {
        if tab.private || tab.home.is_null() {
            return;
        }
        let visits = self.visits.borrow();
        let top = visits.top();
        unsafe {
            gtk_widget_set_visible(tab.frequent_box, (!top.is_empty()).into());
            for (i, button) in tab.frequent_buttons.iter().enumerate() {
                gtk_widget_set_visible(*button, (i < top.len()).into());
                if let Some(url) = top.get(i) {
                    let label = CString::new(frequent::label(url)).unwrap();
                    let tooltip = CString::new(*url).unwrap();
                    gtk_label_set_text(gtk_button_get_child(*button), label.as_ptr());
                    gtk_widget_set_tooltip_text(*button, tooltip.as_ptr());
                }
            }
        }
    }

    fn new_tab(&self, private: bool) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            let page = gtk_box_new(VERTICAL, 0);
            let home = gtk_overlay_new();
            gtk_widget_set_vexpand(home, 1);
            // Blank tabs share a texture. The last picture releases it on navigation.
            let picture =
                if let Some(tab) = self.tabs.borrow().iter().find(|tab| !tab.home.is_null()) {
                    gtk_picture_new_for_paintable(gtk_picture_get_paintable(tab.picture))
                } else {
                    let texture = wallpaper(self.dark.get());
                    let picture = gtk_picture_new_for_paintable(texture);
                    g_object_unref(texture);
                    picture
                };
            gtk_picture_set_content_fit(picture, 2); // GTK_CONTENT_FIT_COVER
            gtk_overlay_set_child(home, picture);
            let content = gtk_box_new(VERTICAL, 20);

            connect(
                home,
                c"get-child-position",
                position_home as *const (),
                self,
            );
            gtk_overlay_add_overlay(home, content);

            let brand = gtk_box_new(HORIZONTAL, 10);
            gtk_widget_set_halign(brand, CENTER);
            let texture = decode_texture(include_bytes!("../assets/asta.png"));
            let image = gtk_image_new_from_paintable(texture);
            g_object_unref(texture);
            gtk_image_set_pixel_size(image, 66);
            gtk_box_append(brand, image);
            let heading = gtk_label_new(c"Asta".as_ptr());
            gtk_widget_add_css_class(heading, c"wordmark".as_ptr());
            gtk_box_append(brand, heading);
            gtk_box_append(content, brand);

            let form = gtk_box_new(HORIZONTAL, 4);
            gtk_widget_add_css_class(form, c"search".as_ptr());
            let search = gtk_entry_new();
            gtk_widget_set_hexpand(search, 1);
            gtk_entry_set_placeholder_text(search, c"Cari di web atau ketik alamat".as_ptr());
            gtk_accessible_update_property(search, 4, c"Pencarian web".as_ptr(), -1i32);
            gtk_entry_set_icon_from_icon_name(search, 0, c"system-search-symbolic".as_ptr());
            connect(search, c"activate", address_entered as *const (), self);
            let submit = icon_button(c"go-next-symbolic", c"Cari atau buka alamat");
            connect(submit, c"clicked", submit_search as *const (), self);
            gtk_box_append(form, search);
            gtk_box_append(form, submit);
            gtk_box_append(content, form);
            let links = gtk_box_new(HORIZONTAL, 10);
            gtk_widget_set_halign(links, CENTER);
            let shortcuts = LINKS.map(|(name, url)| {
                let button = gtk_button_new_with_label(name.as_ptr());
                gtk_widget_add_css_class(button, c"shortcut".as_ptr());
                gtk_widget_set_tooltip_text(button, url.as_ptr());
                connect(button, c"clicked", shortcut_clicked as *const (), self);
                gtk_box_append(links, button);
                button
            });
            gtk_box_append(content, links);
            let frequent_box = gtk_box_new(VERTICAL, 6);
            let caption = gtk_label_new(
                if private {
                    c"Incognito · Sesi sementara"
                } else {
                    c"Sering dikunjungi"
                }
                .as_ptr(),
            );
            gtk_widget_add_css_class(caption, c"caption".as_ptr());
            gtk_widget_set_halign(caption, CENTER);
            gtk_box_append(frequent_box, caption);
            let mut frequent_buttons = [null_mut(); 3];
            if !private {
                let row = gtk_box_new(HORIZONTAL, 6);
                gtk_widget_set_halign(row, CENTER);
                for button in &mut frequent_buttons {
                    *button = gtk_button_new_with_label(c"".as_ptr());
                    let text = gtk_button_get_child(*button);
                    gtk_label_set_ellipsize(text, 2);
                    gtk_label_set_max_width_chars(text, 16);
                    gtk_widget_add_css_class(*button, c"shortcut".as_ptr());
                    connect(*button, c"clicked", frequent_clicked as *const (), self);
                    gtk_box_append(row, *button);
                }
                gtk_box_append(frequent_box, row);
            }
            gtk_box_append(content, frequent_box);
            gtk_box_append(page, home);

            let tab_header = gtk_box_new(HORIZONTAL, 6);
            let label = gtk_label_new(c"Tab baru".as_ptr());
            gtk_label_set_ellipsize(label, 3); // PANGO_ELLIPSIZE_END
            gtk_label_set_max_width_chars(label, 22);
            gtk_widget_set_size_request(label, 120, -1);
            let close = icon_button(c"window-close-symbolic", c"Tutup tab");
            connect(close, c"clicked", close_button as *const (), self);
            gtk_box_append(tab_header, label);
            gtk_box_append(tab_header, close);

            self.tabs.borrow_mut().push(Tab {
                page,
                home,
                picture,
                search,
                shortcuts,
                private,
                frequent_box,
                frequent_buttons,
                label,
                close,
                view: null_mut(),
                protected: false,
                restoring: false,
            });
            let index = gtk_notebook_append_page(window.notebook, page, tab_header);
            gtk_notebook_set_tab_reorderable(window.notebook, page, 1);
            gtk_notebook_set_current_page(window.notebook, index);
            gtk_widget_grab_focus(search);
        }
    }

    fn close_tab(&self, tab: Tab) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            if self.tabs.borrow().len() == 1 {
                gtk_window_close(window.widget);
                return;
            }
            self.tabs.borrow_mut().retain(|item| item.page != tab.page);
            self.sleeping.borrow_mut().remove(&tab.page);
            if tab.private && !self.tabs.borrow().iter().any(|item| item.private) {
                self.end_private_session();
            }
            let index = gtk_notebook_page_num(window.notebook, tab.page);
            gtk_notebook_remove_page(window.notebook, index);
        }
    }

    fn select_adjacent_tab(&self, offset: c_int) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            let count = gtk_notebook_get_n_pages(window.notebook);
            if count > 1 {
                let current = gtk_notebook_get_current_page(window.notebook);
                gtk_notebook_set_current_page(
                    window.notebook,
                    (current + offset).rem_euclid(count),
                );
            }
        }
    }

    fn navigate(&self, tab: Tab, uri: &CStr) {
        if !load_webkit() {
            if let Some(window) = self.window.get() {
                unsafe {
                    gtk_editable_set_text(window.entry, c"".as_ptr());
                    gtk_entry_set_placeholder_text(
                        window.entry,
                        c"WebKitGTK 6.0 gagal dimuat".as_ptr(),
                    );
                }
            }
            eprintln!("WebKitGTK 6.0 gagal dimuat. Periksa paket libwebkitgtk-6.0-4.");
            return;
        }
        let view = if tab.view.is_null() {
            self.create_view(tab, null_mut())
        } else {
            tab.view
        };
        unsafe {
            if let Some(window) = self.window.get() {
                gtk_editable_set_text(window.entry, uri.as_ptr());
            }
            gtk_widget_grab_focus(view);
            webkit_web_view_load_uri(view, uri.as_ptr());
        }
    }

    fn end_private_session(&self) {
        let session = self.private_session.replace(null_mut());
        if !session.is_null() {
            unsafe { g_object_unref(session) };
        }
    }

    unsafe fn session_for(&self, private: bool) -> Object {
        unsafe {
            if private {
                if self.private_session.get().is_null() {
                    self.private_session
                        .set(webkit_network_session_new_ephemeral());
                }
                return self.private_session.get();
            }
            if self.session.get().is_null() {
                let data = profile_path(g_get_user_data_dir());
                let cache = profile_path(g_get_user_cache_dir());
                let session = webkit_network_session_new(data.as_ptr(), cache.as_ptr());
                use std::os::unix::{ffi::OsStrExt, fs::DirBuilderExt};
                let directory = std::path::Path::new(std::ffi::OsStr::from_bytes(data.to_bytes()))
                    .join("cookies");
                if let Err(error) = std::fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(&directory)
                {
                    eprintln!("Cookie hanya tersedia dalam sesi ini: {error}");
                } else {
                    let path =
                        CString::new(directory.join("cookies.sqlite").as_os_str().as_bytes())
                            .unwrap();
                    const SQLITE: c_int = 1;
                    webkit_cookie_manager_set_persistent_storage(
                        webkit_network_session_get_cookie_manager(session),
                        path.as_ptr(),
                        SQLITE,
                    );
                }
                self.session.set(session);
            }
            self.session.get()
        }
    }

    fn create_view(&self, tab: Tab, parent: Object) -> Object {
        unsafe {
            let session = self.session_for(tab.private);
            let (property, value) = if parent.is_null() {
                (c"network-session", session)
            } else {
                (c"related-view", parent)
            };
            let view = g_object_new(
                webkit_web_view_get_type(),
                property.as_ptr(),
                value,
                std::ptr::null::<std::ffi::c_char>(),
            );
            // Minimize WebKit page and spare process caches on this low-memory profile.
            webkit_web_context_set_cache_model(webkit_web_view_get_context(view), 0);
            let protected = !parent.is_null() || !install_edit_guard(view, self);
            {
                let mut tabs = self.tabs.borrow_mut();
                if let Some(item) = tabs.iter_mut().find(|item| item.page == tab.page) {
                    item.view = view;
                    item.restoring = item.home.is_null();
                    item.home = null_mut();
                    item.protected = protected;
                }
            }
            connect(view, c"load-changed", record_visit as *const (), self);
            connect(
                view,
                c"decide-policy",
                protect_submission as *const (),
                self,
            );
            for signal in [
                c"notify::is-playing-audio",
                c"notify::camera-capture-state",
                c"notify::microphone-capture-state",
                c"notify::display-capture-state",
            ] {
                connect(view, signal, media_changed as *const (), self);
            }
            connect(view, c"create", open_link as *const (), self);
            connect(view, c"notify::uri", view_uri as *const (), self);
            connect(view, c"notify::title", view_title as *const (), self);
            connect(view, c"notify::is-loading", view_loading as *const (), self);
            connect(
                webkit_web_view_get_back_forward_list(view),
                c"changed",
                history_changed as *const (),
                self,
            );
            if !tab.home.is_null() {
                gtk_box_remove(tab.page, tab.home);
            }
            gtk_widget_set_vexpand(view, 1);
            gtk_box_append(tab.page, view);
            view
        }
    }

    fn update_controls(&self, tab: Tab) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            let has_view = !tab.view.is_null();
            let going_back = has_view && webkit_web_view_can_go_back(tab.view) != 0;
            let going_forward = has_view && webkit_web_view_can_go_forward(tab.view) != 0;
            g_simple_action_set_enabled(window.back, going_back.into());
            g_simple_action_set_enabled(window.forward, going_forward.into());
            let loading = has_view && webkit_web_view_is_loading(tab.view) != 0;
            let (icon, tooltip) = if loading {
                (c"process-stop-symbolic", c"Hentikan pemuatan")
            } else {
                (c"view-refresh-symbolic", c"Muat ulang (Ctrl+R)")
            };
            gtk_button_set_icon_name(window.reload, icon.as_ptr());
            gtk_widget_set_tooltip_text(window.reload, tooltip.as_ptr());
        }
    }

    fn update_address(&self, tab: Tab) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            let uri = if tab.view.is_null() {
                null_mut()
            } else {
                webkit_web_view_get_uri(tab.view)
            };
            let uri = if uri.is_null() { c"".as_ptr() } else { uri };
            gtk_editable_set_text(window.entry, uri);
            gtk_entry_set_placeholder_text(window.entry, c"Masukkan alamat atau cari".as_ptr());
        }
    }

    fn update_title(&self, tab: Tab, active: bool) {
        unsafe {
            let title = if tab.view.is_null() {
                null_mut()
            } else {
                webkit_web_view_get_title(tab.view)
            };
            let fallback = if tab.view.is_null() {
                c"Tab baru"
            } else {
                c"Memuat…"
            };
            let title = if title.is_null() || *title == 0 {
                fallback.as_ptr()
            } else {
                title
            };
            let private_title;
            let title = if tab.private {
                private_title = CString::new(format!(
                    "◈ Incognito · {}",
                    CStr::from_ptr(title).to_string_lossy()
                ))
                .unwrap();
                private_title.as_ptr()
            } else {
                title
            };
            gtk_label_set_text(tab.label, title);
            if active && let Some(window) = self.window.get() {
                let title = CStr::from_ptr(title).to_string_lossy();
                if let Ok(title) = CString::new(format!("Asta · {title}")) {
                    gtk_window_set_title(window.widget, title.as_ptr());
                }
            }
        }
    }
}

#[repr(C)]
struct Allocation {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

// Center the search area above the horizon, leaving space for narrow windows.
extern "C" fn position_home(
    overlay: Object,
    child: Object,
    rect: &mut Allocation,
    _: &App,
) -> c_int {
    unsafe {
        let width = gtk_widget_get_width(overlay);
        let height = gtk_widget_get_height(overlay);
        rect.width = (width - 40).clamp(1, 560);
        gtk_widget_measure(
            child,
            VERTICAL,
            rect.width,
            null_mut(),
            &mut rect.height,
            null_mut(),
            null_mut(),
        );
        rect.x = (width - rect.width) / 2;
        rect.y = ((height - rect.height) / 2 - height / 12).max(0);
    }
    1
}

const LINKS: [(&CStr, &CStr); 3] = [
    (c"YouTube", c"https://www.youtube.com/"),
    (c"GitHub", c"https://github.com/"),
    (c"Wikipedia", c"https://id.wikipedia.org/"),
];

unsafe fn wallpaper(dark: bool) -> Object {
    let bytes: &[u8] = if dark {
        include_bytes!("../assets/night.jpg")
    } else {
        include_bytes!("../assets/day.jpg")
    };
    unsafe { decode_texture(bytes) }
}

unsafe fn decode_texture(data: &'static [u8]) -> Object {
    unsafe {
        let bytes = g_bytes_new_static(data.as_ptr(), data.len());
        let texture = gdk_texture_new_from_bytes(bytes, null_mut());
        g_bytes_unref(bytes);
        texture
    }
}

extern "C" fn trim_tabs(data: Object) -> c_int {
    let app = unsafe { &*data.cast::<App>() };
    app.trim_source.set(0);
    app.trim();
    0
}

extern "C" fn media_changed(_: Object, _: Object, app: &App) {
    app.schedule_trim();
}

unsafe fn install_edit_guard(view: Object, app: &App) -> bool {
    // The isolated world reports just a boolean, never the content of a form.
    unsafe {
        let manager = webkit_web_view_get_user_content_manager(view);
        let world = c"asta.guard";
        connect(
            manager,
            c"script-message-received::edited",
            protect_edits as *const (),
            app,
        );
        if webkit_user_content_manager_register_script_message_handler(
            manager,
            c"edited".as_ptr(),
            world.as_ptr(),
        ) == 0
        {
            return false;
        }
        let source = c"(() => { let sent = false; function keep() { if (!sent) { sent = true; window.webkit.messageHandlers.edited.postMessage(true); } } for (const event of ['input','change','submit','play']) document.addEventListener(event, keep, true); })()";
        let script = webkit_user_script_new_for_world(
            source.as_ptr(),
            0,
            0,
            world.as_ptr(),
            null_mut(),
            null_mut(),
        );
        webkit_user_content_manager_add_script(manager, script);
        webkit_user_script_unref(script);
        true
    }
}

extern "C" fn protect_edits(manager: Object, _: Object, app: &App) {
    for tab in app
        .tabs
        .borrow_mut()
        .iter_mut()
        .filter(|tab| !tab.view.is_null())
    {
        if unsafe { webkit_web_view_get_user_content_manager(tab.view) } == manager {
            tab.protected = true;
        }
    }
}

extern "C" fn protect_submission(view: Object, decision: Object, kind: c_int, app: &App) -> c_int {
    if kind == 0 {
        unsafe {
            let action = webkit_navigation_policy_decision_get_navigation_action(decision);
            let request = webkit_navigation_action_get_request(action);
            let method = webkit_uri_request_get_http_method(request);
            if (method.is_null() || CStr::from_ptr(method) != c"GET")
                && let Some(tab) = app.tabs.borrow_mut().iter_mut().find(|t| t.view == view)
            {
                tab.protected = true;
            }
        }
    }
    0
}

extern "C" fn record_visit(view: Object, event: c_int, state: &App) {
    const FINISHED: c_int = 3;
    if event != FINISHED {
        return;
    }
    state.schedule_trim();
    {
        let mut tabs = state.tabs.borrow_mut();
        let Some(tab) = tabs.iter_mut().find(|tab| tab.view == view) else {
            return;
        };
        let restored = std::mem::take(&mut tab.restoring);
        if restored || tab.private {
            return;
        }
    }
    unsafe {
        let resource = webkit_web_view_get_main_resource(view);
        if resource.is_null() {
            return;
        }
        let response = webkit_web_resource_get_response(resource);
        if response.is_null()
            || !(200..300).contains(&webkit_uri_response_get_status_code(response))
        {
            return;
        }
        let uri = webkit_web_view_get_uri(view);
        if uri.is_null() {
            return;
        }
        let url = CStr::from_ptr(uri).to_string_lossy();
        if let Err(error) = state.visits.borrow_mut().record(&url) {
            eprintln!("Riwayat gagal disimpan: {error}");
        }
    }
    if let Some(tab) = state.active_tab() {
        state.refresh_frequent(tab);
    }
}

extern "C" fn frequent_clicked(button: Object, state: &App) {
    let Some(tab) = state.active_tab() else {
        return;
    };
    if tab.private || tab.home.is_null() {
        return;
    }
    if let Some(i) = tab.frequent_buttons.iter().position(|&btn| btn == button) {
        let target = state
            .visits
            .borrow()
            .top()
            .get(i)
            .map(|url| CString::new(*url).unwrap());
        if let Some(uri) = target {
            state.navigate(tab, &uri);
        }
    }
}

extern "C" fn shortcut_clicked(button: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && tab.view.is_null()
        && let Some(index) = tab.shortcuts.iter().position(|&item| item == button)
    {
        state.navigate(tab, LINKS[index].1);
    }
}

extern "C" fn submit_search(_: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && tab.view.is_null()
    {
        address_entered(tab.search, state);
    }
}

extern "C" fn toggle_theme(_: Object, _: Object, state: &App) {
    let dark = !state.dark.get();
    state.apply_theme(dark);
    crate::theme::save(dark);
}

unsafe fn profile_path(base: *const std::ffi::c_char) -> CString {
    let mut path = unsafe { CStr::from_ptr(base) }.to_bytes().to_vec();
    path.extend_from_slice(b"/layar");
    CString::new(path).expect("GLib directory and profile suffix contain no NUL")
}

unsafe fn connect(object: Object, name: &CStr, callback: *const (), state: &App) {
    // Each handler has the signature of its GTK signal. GObject erases that
    // signature when registering the handler and restores it on emission.
    unsafe {
        let callback = std::mem::transmute::<*const (), unsafe extern "C" fn()>(callback);
        g_signal_connect_data(
            object,
            name.as_ptr(),
            callback,
            (state as *const App).cast_mut().cast(),
            None,
            0,
        );
    }
}

unsafe fn action(
    app: Object,
    window: Object,
    name: &CStr,
    detailed: &CStr,
    key: &CStr,
    callback: *const (),
    state: &App,
) -> Object {
    unsafe {
        let action = g_simple_action_new(name.as_ptr(), null_mut());
        connect(action, c"activate", callback, state);
        g_action_map_add_action(window, action);
        if !key.is_empty() {
            let keys = [key.as_ptr(), std::ptr::null()];
            gtk_application_set_accels_for_action(app, detailed.as_ptr(), keys.as_ptr());
        }
        g_object_unref(action);
        action
    }
}

unsafe fn icon_button(icon: &CStr, tooltip: &CStr) -> Object {
    unsafe {
        let button = gtk_button_new_from_icon_name(icon.as_ptr());
        gtk_accessible_update_property(button, 4, tooltip.as_ptr(), -1i32); // LABEL
        gtk_widget_set_tooltip_text(button, tooltip.as_ptr());
        gtk_widget_add_css_class(button, c"flat".as_ptr());
        button
    }
}

unsafe fn focus_address(window: Window) {
    unsafe {
        gtk_widget_grab_focus(window.entry);
        gtk_editable_select_region(window.entry, 0, -1);
    }
}

extern "C" fn activate(app: Object, state: &App) {
    unsafe {
        if let Some(window) = state.window.get() {
            gtk_window_present(window.widget);
            return;
        }
        let widget = gtk_application_window_new(app);
        gtk_window_set_icon_name(widget, c"io.github.Fadhips.Asta".as_ptr());
        gtk_window_set_default_size(widget, 1000, 680);

        let back = action(
            app,
            widget,
            c"back",
            c"win.back",
            c"<Alt>Left",
            go_back as *const (),
            state,
        );
        let forward = action(
            app,
            widget,
            c"forward",
            c"win.forward",
            c"<Alt>Right",
            go_forward as *const (),
            state,
        );
        action(
            app,
            widget,
            c"new-tab",
            c"win.new-tab",
            c"<Control>t",
            new_tab as *const (),
            state,
        );
        action(
            app,
            widget,
            c"close-tab",
            c"win.close-tab",
            c"<Control>w",
            close_tab as *const (),
            state,
        );
        action(
            app,
            widget,
            c"address",
            c"win.address",
            c"<Control>l",
            address_focus as *const (),
            state,
        );
        action(
            app,
            widget,
            c"reload",
            c"win.reload",
            c"<Control>r",
            reload as *const (),
            state,
        );

        action(
            app,
            widget,
            c"next-tab",
            c"win.next-tab",
            c"<Control>Tab",
            next_tab as *const (),
            state,
        );
        action(
            app,
            widget,
            c"previous-tab",
            c"win.previous-tab",
            c"<Control><Shift>Tab",
            previous_tab as *const (),
            state,
        );

        action(
            app,
            widget,
            c"theme",
            c"win.theme",
            c"<Control><Shift>d",
            toggle_theme as *const (),
            state,
        );
        for (name, first, second) in [
            (c"win.address", c"<Control>l", c"<Alt>d"),
            (c"win.reload", c"<Control>r", c"F5"),
        ] {
            let keys = [first.as_ptr(), second.as_ptr(), std::ptr::null()];
            gtk_application_set_accels_for_action(app, name.as_ptr(), keys.as_ptr());
        }
        let css = include_str!("asta.css");
        let provider = gtk_css_provider_new();
        gtk_css_provider_load_from_data(provider, css.as_ptr().cast(), css.len() as isize);
        gtk_style_context_add_provider_for_display(gtk_widget_get_display(widget), provider, 600);
        g_object_unref(provider);
        gtk_widget_add_css_class(widget, c"asta".as_ptr());
        gtk_widget_set_size_request(widget, 400, 400);
        let toolbar = gtk_box_new(HORIZONTAL, 4);
        gtk_widget_add_css_class(toolbar, c"navigation".as_ptr());
        let theme_button = icon_button(c"weather-clear-night-symbolic", c"Mode malam");
        gtk_actionable_set_action_name(theme_button, c"win.theme".as_ptr());
        let back_button = icon_button(c"go-previous-symbolic", c"Kembali (Alt+←)");
        let forward_button = icon_button(c"go-next-symbolic", c"Maju (Alt+→)");
        let reload_button = icon_button(c"view-refresh-symbolic", c"Muat ulang (Ctrl+R)");
        gtk_actionable_set_action_name(back_button, c"win.back".as_ptr());
        gtk_actionable_set_action_name(forward_button, c"win.forward".as_ptr());
        connect(
            reload_button,
            c"clicked",
            reload_clicked as *const (),
            state,
        );
        let entry = gtk_entry_new();
        gtk_accessible_update_property(entry, 4, c"Alamat atau pencarian".as_ptr(), -1i32);
        gtk_widget_set_hexpand(entry, 1);
        gtk_widget_set_margin_start(entry, 6);
        gtk_widget_set_margin_end(entry, 6);
        gtk_entry_set_icon_from_icon_name(entry, 0, c"system-search-symbolic".as_ptr());
        connect(entry, c"activate", address_entered as *const (), state);
        for child in [
            back_button,
            forward_button,
            reload_button,
            entry,
            theme_button,
        ] {
            gtk_box_append(toolbar, child);
        }

        let notebook = gtk_notebook_new();
        gtk_widget_set_vexpand(notebook, 1);
        gtk_notebook_set_scrollable(notebook, 1);
        let add = icon_button(c"list-add-symbolic", c"Tab baru (Ctrl+T)");
        gtk_actionable_set_action_name(add, c"win.new-tab".as_ptr());
        action(
            app,
            widget,
            c"private",
            c"win.private",
            c"<Control><Shift>n",
            private_tab as *const (),
            state,
        );
        let buttons = gtk_box_new(HORIZONTAL, 4);
        let incognito = gtk_button_new_with_label(c"◈ Incognito".as_ptr());
        gtk_widget_add_css_class(incognito, c"incognito".as_ptr());
        gtk_actionable_set_action_name(incognito, c"win.private".as_ptr());
        gtk_widget_set_tooltip_text(incognito, c"Buka tab Incognito (Ctrl+Shift+N)".as_ptr());
        gtk_box_append(buttons, add);
        gtk_box_append(buttons, incognito);
        gtk_notebook_set_action_widget(notebook, buttons, 1);
        connect(notebook, c"switch-page", switch_page as *const (), state);
        connect(notebook, c"notify::page", focus_page as *const (), state);
        connect(widget, c"close-request", window_closed as *const (), state);

        gtk_window_set_child(widget, notebook);
        state.window.set(Some(Window {
            widget,
            toolbar,
            theme_button,
            notebook,
            entry,
            reload: reload_button,
            back,
            forward,
        }));
        state.apply_theme(crate::theme::dark());
        state.new_tab(false);
        gtk_window_present(widget);
    }
}

extern "C" fn window_closed(_: Object, state: &App) -> c_int {
    let source = state.trim_source.replace(0);
    if source != 0 {
        unsafe {
            g_source_remove(source);
        }
    }
    state.sleeping.borrow_mut().clear();
    state.window.set(None);
    state.tabs.borrow_mut().clear();
    state.end_private_session();
    0
}

extern "C" fn focus_page(_: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab() {
        unsafe {
            gtk_widget_grab_focus(if tab.view.is_null() {
                tab.search
            } else {
                tab.view
            });
        }
    }
}

extern "C" fn switch_page(_: Object, page: Object, _: u32, state: &App) {
    if let (Some(tab), Some(window)) = (state.select_page(page), state.window.get()) {
        // Keep a single toolbar immediately below the notebook tabs.
        unsafe {
            let parent = gtk_widget_get_parent(window.toolbar);
            if parent != page {
                if !parent.is_null() {
                    g_object_ref(window.toolbar);
                    gtk_box_remove(parent, window.toolbar);
                }
                gtk_box_prepend(page, window.toolbar);
                if !parent.is_null() {
                    g_object_unref(window.toolbar);
                }
            }
        }
        unsafe {
            gtk_editable_set_enable_undo(window.entry, 0);
            if tab.private {
                gtk_widget_add_css_class(window.widget, c"private".as_ptr());
            } else {
                gtk_widget_remove_css_class(window.widget, c"private".as_ptr());
            }
        }
        state.refresh_frequent(tab);
        state.update_controls(tab);
        state.update_address(tab);
        unsafe {
            gtk_editable_set_enable_undo(window.entry, 1);
        }
        state.update_title(tab, true);
    }
}

extern "C" fn open_link(parent: Object, action: Object, state: &App) -> Object {
    if state.window.get().is_none()
        || unsafe { webkit_navigation_action_is_user_gesture(action) } == 0
    {
        return null_mut();
    }
    let mode = state
        .tabs
        .borrow_mut()
        .iter_mut()
        .find(|tab| tab.view == parent)
        .map(|tab| {
            tab.protected = true;
            tab.private
        });
    let Some(private) = mode else {
        return null_mut();
    };
    state.new_tab(private);
    let Some(tab) = state.active_tab() else {
        return null_mut();
    };
    let view = state.create_view(tab, parent);
    unsafe {
        gtk_widget_grab_focus(view);
        // The tab owns its child. WebKit takes a separate reference on return.
        g_object_ref(view)
    }
}

extern "C" fn view_title(view: Object, _: Object, state: &App) {
    let tab = state
        .tabs
        .borrow()
        .iter()
        .copied()
        .find(|tab| tab.view == view);
    if let Some(tab) = tab {
        state.update_title(
            tab,
            state
                .active_tab()
                .is_some_and(|active| active.page == tab.page),
        );
    }
}

extern "C" fn view_uri(view: Object, _: Object, state: &App) {
    if let (Some(window), Some(tab)) = (state.window.get(), state.active_tab())
        && tab.view == view
    {
        unsafe {
            let focus = gtk_window_get_focus(window.widget);
            if focus.is_null()
                || (focus != window.entry && gtk_widget_is_ancestor(focus, window.entry) == 0)
            {
                state.update_address(tab);
            }
        }
    }
}

extern "C" fn view_loading(view: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && tab.view == view
    {
        state.update_controls(tab);
    }
}

extern "C" fn history_changed(_: Object, _: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab() {
        state.update_controls(tab);
    }
}

extern "C" fn new_tab(_: Object, _: Object, state: &App) {
    state.new_tab(false);
}

extern "C" fn private_tab(_: Object, _: Object, state: &App) {
    state.new_tab(true);
}

extern "C" fn next_tab(_: Object, _: Object, state: &App) {
    state.select_adjacent_tab(1);
}

extern "C" fn previous_tab(_: Object, _: Object, state: &App) {
    state.select_adjacent_tab(-1);
}

extern "C" fn close_tab(_: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab() {
        state.close_tab(tab);
    }
}

extern "C" fn close_button(button: Object, state: &App) {
    let tab = state
        .tabs
        .borrow()
        .iter()
        .copied()
        .find(|tab| tab.close == button);
    if let Some(tab) = tab {
        state.close_tab(tab);
    }
}

extern "C" fn address_focus(_: Object, _: Object, state: &App) {
    if let Some(window) = state.window.get() {
        unsafe { focus_address(window) };
    }
}

extern "C" fn address_entered(entry: Object, state: &App) {
    unsafe {
        gtk_widget_set_tooltip_text(entry, null_mut());
    }
    let input = unsafe { CStr::from_ptr(gtk_editable_get_text(entry)) }
        .to_string_lossy()
        .into_owned();
    match address::destination(&input) {
        Ok(Some(uri)) => {
            if let (Some(tab), Ok(uri)) = (state.active_tab(), CString::new(uri)) {
                state.navigate(tab, &uri);
            }
        }
        Ok(None) => {
            if let Some(tab) = state.active_tab() {
                state.update_address(tab);
            }
        }
        Err(message) => unsafe {
            if let Ok(message) = CString::new(message) {
                gtk_widget_set_tooltip_text(entry, message.as_ptr());
                gtk_editable_select_region(entry, 0, -1);
            }
        },
    }
}

extern "C" fn go_back(_: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && !tab.view.is_null()
    {
        unsafe {
            gtk_widget_grab_focus(tab.view);
            webkit_web_view_go_back(tab.view);
        }
    }
}

extern "C" fn go_forward(_: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && !tab.view.is_null()
    {
        unsafe {
            gtk_widget_grab_focus(tab.view);
            webkit_web_view_go_forward(tab.view);
        }
    }
}

extern "C" fn reload(_: Object, _: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && !tab.view.is_null()
    {
        unsafe { webkit_web_view_reload(tab.view) };
    }
}

extern "C" fn reload_clicked(_: Object, state: &App) {
    if let Some(tab) = state.active_tab()
        && !tab.view.is_null()
    {
        unsafe {
            if webkit_web_view_is_loading(tab.view) != 0 {
                webkit_web_view_stop_loading(tab.view);
            } else {
                webkit_web_view_reload(tab.view);
            }
        }
    }
}

pub fn run() {
    if std::env::var_os("GSK_RENDERER").is_none() {
        // Set the GTK renderer before initializing native libraries or threads.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
    let state = App {
        visits: RefCell::new(frequent::Frequent::load()),
        ..App::default()
    };
    // The application owns the window and actions. All signal data points to
    // this stack value, which outlives the application and its signals.
    let status = unsafe {
        let app = gtk_application_new(c"io.github.Fadhips.Asta".as_ptr(), 0);
        connect(app, c"activate", activate as *const (), &state);
        let status = g_application_run(app, 0, null_mut());
        g_object_unref(app);
        state.end_private_session();
        let session = state.session.get();
        if !session.is_null() {
            g_object_unref(session);
        }
        status
    };
    std::process::exit(status);
}

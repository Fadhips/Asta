use crate::address;
use crate::ffi::*;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, c_int};
use std::ptr::null_mut;

const HORIZONTAL: c_int = 0;
const VERTICAL: c_int = 1;
const CENTER: c_int = 3;

#[derive(Clone, Copy)]
struct Tab {
    page: Object,
    home: Object,
    label: Object,
    close: Object,
    view: Object,
}

#[derive(Clone, Copy)]
struct Window {
    widget: Object,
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

    fn new_tab(&self) {
        let Some(window) = self.window.get() else {
            return;
        };
        unsafe {
            let page = gtk_box_new(VERTICAL, 0);
            let home = gtk_box_new(VERTICAL, 12);
            gtk_widget_set_halign(home, CENTER);
            gtk_widget_set_valign(home, CENTER);
            gtk_widget_set_vexpand(home, 1);

            let logo = include_bytes!("../assets/asta.png");
            let bytes = g_bytes_new_static(logo.as_ptr(), logo.len());
            let texture = gdk_texture_new_from_bytes(bytes, null_mut());
            g_bytes_unref(bytes);
            if !texture.is_null() {
                let image = gtk_image_new_from_paintable(texture);
                g_object_unref(texture);
                gtk_image_set_pixel_size(image, 100);
                gtk_box_append(home, image);
            }
            let heading = gtk_label_new(null_mut());
            gtk_label_set_markup(
                heading,
                c"<span size='48000' weight='bold'>Asta</span>".as_ptr(),
            );
            let hint = gtk_label_new(c"Ketik alamat atau cari dengan Yahoo Search".as_ptr());
            gtk_widget_add_css_class(hint, c"dim-label".as_ptr());
            gtk_box_append(home, heading);
            gtk_box_append(home, hint);
            gtk_box_append(page, home);

            let tab_header = gtk_box_new(HORIZONTAL, 6);
            let label = gtk_label_new(c"Tab baru".as_ptr());
            gtk_label_set_ellipsize(label, 3); // PANGO_ELLIPSIZE_END
            gtk_label_set_max_width_chars(label, 22);
            gtk_widget_set_size_request(label, 80, -1);
            let close = icon_button(c"window-close-symbolic", c"Tutup tab");
            connect(close, c"clicked", close_button as *const (), self);
            gtk_box_append(tab_header, label);
            gtk_box_append(tab_header, close);

            self.tabs.borrow_mut().push(Tab {
                page,
                home,
                label,
                close,
                view: null_mut(),
            });
            let index = gtk_notebook_append_page(window.notebook, page, tab_header);
            gtk_notebook_set_tab_reorderable(window.notebook, page, 1);
            gtk_notebook_set_current_page(window.notebook, index);
            focus_address(window);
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
            gtk_widget_grab_focus(view);
            webkit_web_view_load_uri(view, uri.as_ptr());
        }
    }

    fn create_view(&self, tab: Tab, parent: Object) -> Object {
        unsafe {
            let mut session = self.session.get();
            if session.is_null() {
                let data = profile_path(g_get_user_data_dir());
                let cache = profile_path(g_get_user_cache_dir());
                session = webkit_network_session_new(data.as_ptr(), cache.as_ptr());
                self.session.set(session);
            }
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
            {
                let mut tabs = self.tabs.borrow_mut();
                if let Some(item) = tabs.iter_mut().find(|item| item.page == tab.page) {
                    item.view = view;
                }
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
            gtk_box_remove(tab.page, tab.home);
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

        let toolbar = gtk_box_new(HORIZONTAL, 4);
        gtk_widget_set_margin_start(toolbar, 8);
        gtk_widget_set_margin_end(toolbar, 8);
        gtk_widget_set_margin_top(toolbar, 5);
        gtk_widget_set_margin_bottom(toolbar, 5);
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
        connect(entry, c"activate", address_entered as *const (), state);
        for child in [back_button, forward_button, reload_button, entry] {
            gtk_box_append(toolbar, child);
        }

        let notebook = gtk_notebook_new();
        gtk_widget_set_vexpand(notebook, 1);
        gtk_notebook_set_scrollable(notebook, 1);
        let add = icon_button(c"tab-new-symbolic", c"Tab baru (Ctrl+T)");
        gtk_actionable_set_action_name(add, c"win.new-tab".as_ptr());
        gtk_notebook_set_action_widget(notebook, add, 1); // GTK_PACK_END
        connect(notebook, c"switch-page", switch_page as *const (), state);
        connect(widget, c"close-request", window_closed as *const (), state);

        let layout = gtk_box_new(VERTICAL, 0);
        gtk_box_append(layout, toolbar);
        gtk_box_append(layout, notebook);
        gtk_window_set_child(widget, layout);
        state.window.set(Some(Window {
            widget,
            notebook,
            entry,
            reload: reload_button,
            back,
            forward,
        }));
        state.new_tab();
        gtk_window_present(widget);
    }
}

extern "C" fn window_closed(_: Object, state: &App) -> c_int {
    state.window.set(None);
    state.tabs.borrow_mut().clear();
    0
}

extern "C" fn switch_page(_: Object, page: Object, _: u32, state: &App) {
    if let Some(tab) = state.tab_for_page(page) {
        state.update_controls(tab);
        state.update_address(tab);
        state.update_title(tab, true);
    }
}

extern "C" fn open_link(parent: Object, action: Object, state: &App) -> Object {
    if state.window.get().is_none()
        || unsafe { webkit_navigation_action_is_user_gesture(action) } == 0
    {
        return null_mut();
    }
    state.new_tab();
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
    state.new_tab();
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
    let input = unsafe { CStr::from_ptr(gtk_editable_get_text(entry)) }.to_string_lossy();
    match address::destination(&input) {
        Ok(Some(uri)) => {
            if let (Some(tab), Ok(uri)) = (state.active_tab(), CString::new(uri)) {
                unsafe { gtk_editable_set_text(entry, uri.as_ptr()) };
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
                gtk_editable_set_text(entry, c"".as_ptr());
                gtk_entry_set_placeholder_text(entry, message.as_ptr());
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
    let state = App::default();
    // The application owns the window and actions. All signal data points to
    // this stack value, which outlives the application and its signals.
    let status = unsafe {
        let app = gtk_application_new(c"io.github.Fadhips.Asta".as_ptr(), 0);
        connect(app, c"activate", activate as *const (), &state);
        let status = g_application_run(app, 0, null_mut());
        g_object_unref(app);
        let session = state.session.get();
        if !session.is_null() {
            g_object_unref(session);
        }
        status
    };
    std::process::exit(status);
}

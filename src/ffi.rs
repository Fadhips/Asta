//! The subset of the Linux system libraries used by Asta.
//! Use runtime sonames so a build does not require development packages.

use std::ffi::{c_char, c_int, c_ulong, c_void};
use std::sync::OnceLock;

pub type Object = *mut c_void;
type Callback = unsafe extern "C" fn();

#[link(name = "libgtk-4.so.1", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    pub fn gtk_widget_remove_css_class(widget: Object, class: *const c_char);
    pub fn gtk_settings_get_default() -> Object;
    pub fn gtk_widget_get_display(widget: Object) -> Object;
    pub fn gtk_css_provider_new() -> Object;
    pub fn gtk_css_provider_load_from_data(provider: Object, data: *const c_char, len: isize);
    pub fn gtk_style_context_add_provider_for_display(
        display: Object,
        provider: Object,
        priority: u32,
    );
    pub fn gtk_box_prepend(container: Object, child: Object);
    pub fn gtk_widget_get_parent(widget: Object) -> Object;
    pub fn gtk_widget_get_width(widget: Object) -> c_int;
    pub fn gtk_widget_get_height(widget: Object) -> c_int;
    pub fn gtk_widget_measure(
        widget: Object,
        orientation: c_int,
        for_size: c_int,
        minimum: *mut c_int,
        natural: *mut c_int,
        min_baseline: *mut c_int,
        nat_baseline: *mut c_int,
    );
    pub fn gtk_overlay_new() -> Object;
    pub fn gtk_overlay_set_child(overlay: Object, child: Object);
    pub fn gtk_overlay_add_overlay(overlay: Object, child: Object);
    pub fn gtk_picture_new_for_paintable(texture: Object) -> Object;
    pub fn gtk_picture_set_content_fit(picture: Object, fit: c_int);
    pub fn gtk_picture_get_paintable(picture: Object) -> Object;
    pub fn gtk_picture_set_paintable(picture: Object, texture: Object);
    pub fn gtk_widget_set_visible(widget: Object, visible: c_int);
    pub fn gtk_button_get_child(button: Object) -> Object;
    pub fn gtk_editable_set_enable_undo(entry: Object, enabled: c_int);
    pub fn gtk_button_new_with_label(label: *const c_char) -> Object;
    pub fn gtk_entry_set_icon_from_icon_name(entry: Object, position: c_int, icon: *const c_char);
    pub fn gtk_window_set_icon_name(window: Object, name: *const c_char);
    pub fn gdk_texture_new_from_bytes(bytes: Object, error: Object) -> Object;
    pub fn gtk_image_new_from_paintable(texture: Object) -> Object;
    pub fn gtk_image_set_pixel_size(image: Object, size: c_int);
    pub fn gtk_application_new(id: *const c_char, flags: c_int) -> Object;
    pub fn gtk_application_window_new(app: Object) -> Object;
    pub fn gtk_application_set_accels_for_action(
        app: Object,
        action: *const c_char,
        accelerators: *const *const c_char,
    );
    pub fn gtk_window_set_title(window: Object, title: *const c_char);
    pub fn gtk_window_set_default_size(window: Object, width: c_int, height: c_int);
    pub fn gtk_window_set_child(window: Object, child: Object);
    pub fn gtk_window_present(window: Object);
    pub fn gtk_window_close(window: Object);
    pub fn gtk_window_get_focus(window: Object) -> Object;
    pub fn gtk_box_new(orientation: c_int, spacing: c_int) -> Object;
    pub fn gtk_box_append(container: Object, child: Object);
    pub fn gtk_box_remove(container: Object, child: Object);
    pub fn gtk_notebook_new() -> Object;
    pub fn gtk_notebook_get_n_pages(notebook: Object) -> c_int;
    pub fn gtk_notebook_set_tab_reorderable(notebook: Object, child: Object, reorderable: c_int);
    pub fn gtk_notebook_set_scrollable(notebook: Object, scrollable: c_int);
    pub fn gtk_notebook_set_action_widget(notebook: Object, widget: Object, pack_type: c_int);
    pub fn gtk_notebook_append_page(notebook: Object, child: Object, label: Object) -> c_int;
    pub fn gtk_notebook_get_current_page(notebook: Object) -> c_int;
    pub fn gtk_notebook_get_nth_page(notebook: Object, number: c_int) -> Object;
    pub fn gtk_notebook_page_num(notebook: Object, child: Object) -> c_int;
    pub fn gtk_notebook_set_current_page(notebook: Object, number: c_int);
    pub fn gtk_notebook_remove_page(notebook: Object, number: c_int);
    pub fn gtk_label_new(text: *const c_char) -> Object;
    pub fn gtk_label_set_text(label: Object, text: *const c_char);
    pub fn gtk_label_set_ellipsize(label: Object, mode: c_int);
    pub fn gtk_label_set_max_width_chars(label: Object, width: c_int);
    pub fn gtk_widget_set_halign(widget: Object, align: c_int);
    pub fn gtk_widget_set_size_request(widget: Object, width: c_int, height: c_int);
    pub fn gtk_widget_add_css_class(widget: Object, class: *const c_char);
    pub fn gtk_button_new_from_icon_name(icon: *const c_char) -> Object;
    pub fn gtk_button_set_icon_name(button: Object, icon: *const c_char);
    pub fn gtk_entry_new() -> Object;
    pub fn gtk_entry_set_placeholder_text(entry: Object, text: *const c_char);
    pub fn gtk_editable_get_text(entry: Object) -> *const c_char;
    pub fn gtk_editable_set_text(entry: Object, text: *const c_char);
    pub fn gtk_editable_select_region(entry: Object, start: c_int, end: c_int);
    pub fn gtk_widget_set_tooltip_text(widget: Object, text: *const c_char);
    pub fn gtk_widget_set_margin_start(widget: Object, margin: c_int);
    pub fn gtk_widget_set_margin_end(widget: Object, margin: c_int);
    pub fn gtk_widget_set_hexpand(widget: Object, expand: c_int);
    pub fn gtk_widget_set_vexpand(widget: Object, expand: c_int);
    pub fn gtk_widget_grab_focus(widget: Object) -> c_int;
    pub fn gtk_widget_is_ancestor(widget: Object, ancestor: Object) -> c_int;
    pub fn gtk_accessible_update_property(accessible: Object, first_property: c_int, ...);
    pub fn gtk_actionable_set_action_name(widget: Object, action: *const c_char);
}

#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    pub fn g_signal_connect_data(
        instance: Object,
        name: *const c_char,
        callback: Callback,
        data: Object,
        destroy: Option<unsafe extern "C" fn(Object, Object)>,
        flags: c_int,
    ) -> c_ulong;
    pub fn g_object_set(object: Object, name: *const c_char, ...);
    pub fn g_object_new(object_type: usize, first_property: *const c_char, ...) -> Object;
    pub fn g_object_ref(object: Object) -> Object;
    pub fn g_object_unref(object: Object);
}

#[link(name = "libgio-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    pub fn g_application_run(app: Object, argc: c_int, argv: *mut *mut c_char) -> c_int;
    pub fn g_simple_action_new(name: *const c_char, parameter_type: Object) -> Object;
    pub fn g_simple_action_set_enabled(action: Object, enabled: c_int);
    pub fn g_action_map_add_action(map: Object, action: Object);
}

#[link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    pub fn g_timeout_add(
        interval: u32,
        callback: extern "C" fn(Object) -> c_int,
        data: Object,
    ) -> u32;
    pub fn g_source_remove(id: u32) -> c_int;
    pub fn g_bytes_new_static(data: *const u8, size: usize) -> Object;
    pub fn g_bytes_unref(bytes: Object);
    pub fn g_get_user_data_dir() -> *const c_char;
    pub fn g_get_user_cache_dir() -> *const c_char;
}

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> Object;
    fn dlsym(handle: Object, name: *const c_char) -> Object;
    fn dlclose(handle: Object) -> c_int;
}

macro_rules! webkit_api {
    ($(pub fn $name:ident($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
        struct WebKit {
            $($name: unsafe extern "C" fn($($kind),*) $(-> $result)?,)*
        }

        static WEBKIT: OnceLock<Option<WebKit>> = OnceLock::new();

        pub fn load_webkit() -> bool {
            WEBKIT.get_or_init(|| unsafe {
                // RTLD_NOW resolves dependencies up front. A successful
                // handle stays loaded for the lifetime of GTK's web objects.
                let handle = dlopen(c"libwebkitgtk-6.0.so.4".as_ptr(), 2);
                if handle.is_null() {
                    return None;
                }
                $(
                    let symbol = concat!(stringify!($name), "\0").as_ptr().cast();
                    let $name = dlsym(handle, symbol);
                    if $name.is_null() {
                        dlclose(handle);
                        return None;
                    }
                    let $name = std::mem::transmute::<
                        Object,
                        unsafe extern "C" fn($($kind),*) $(-> $result)?
                    >($name);
                )*
                Some(WebKit { $($name,)* })
            }).is_some()
        }

        $(
            pub unsafe fn $name($($argument: $kind),*) $(-> $result)? {
                let api = WEBKIT.get().and_then(Option::as_ref).expect("WebKit is loaded");
                unsafe { (api.$name)($($argument),*) }
            }
        )*
    };
}

webkit_api! {
    pub fn webkit_web_view_get_session_state(view: Object) -> Object;
    pub fn webkit_web_view_restore_session_state(view: Object, state: Object);
    pub fn webkit_web_view_session_state_unref(state: Object);
    pub fn webkit_back_forward_list_get_current_item(list: Object) -> Object;
    pub fn webkit_web_view_go_to_back_forward_list_item(view: Object, item: Object);
    pub fn webkit_web_view_is_playing_audio(view: Object) -> c_int;
    pub fn webkit_web_view_get_camera_capture_state(view: Object) -> c_int;
    pub fn webkit_web_view_get_microphone_capture_state(view: Object) -> c_int;
    pub fn webkit_web_view_get_display_capture_state(view: Object) -> c_int;
    pub fn webkit_web_view_get_user_content_manager(view: Object) -> Object;
    pub fn webkit_user_content_manager_register_script_message_handler(manager: Object, name: *const c_char, world: *const c_char) -> c_int;
    pub fn webkit_user_script_new_for_world(source: *const c_char, frames: c_int, time: c_int, world: *const c_char, allow: Object, deny: Object) -> Object;
    pub fn webkit_user_content_manager_add_script(manager: Object, script: Object);
    pub fn webkit_user_script_unref(script: Object);
    pub fn webkit_navigation_policy_decision_get_navigation_action(decision: Object) -> Object;
    pub fn webkit_navigation_action_get_request(action: Object) -> Object;
    pub fn webkit_uri_request_get_http_method(request: Object) -> *const c_char;
    pub fn webkit_web_view_get_context(view: Object) -> Object;
    pub fn webkit_web_context_set_cache_model(context: Object, model: c_int);
    pub fn webkit_network_session_new_ephemeral() -> Object;
    pub fn webkit_network_session_get_cookie_manager(session: Object) -> Object;
    pub fn webkit_cookie_manager_set_persistent_storage(manager: Object, path: *const c_char, storage: c_int);
    pub fn webkit_web_view_get_main_resource(view: Object) -> Object;
    pub fn webkit_web_resource_get_response(resource: Object) -> Object;
    pub fn webkit_uri_response_get_status_code(response: Object) -> u32;
    pub fn webkit_network_session_new(data_dir: *const c_char, cache_dir: *const c_char) -> Object;
    pub fn webkit_web_view_get_type() -> usize;
    pub fn webkit_navigation_action_is_user_gesture(action: Object) -> c_int;
    pub fn webkit_web_view_load_uri(view: Object, uri: *const c_char);
    pub fn webkit_web_view_get_back_forward_list(view: Object) -> Object;
    pub fn webkit_web_view_get_uri(view: Object) -> *const c_char;
    pub fn webkit_web_view_get_title(view: Object) -> *const c_char;
    pub fn webkit_web_view_is_loading(view: Object) -> c_int;
    pub fn webkit_web_view_can_go_back(view: Object) -> c_int;
    pub fn webkit_web_view_can_go_forward(view: Object) -> c_int;
    pub fn webkit_web_view_go_back(view: Object);
    pub fn webkit_web_view_go_forward(view: Object);
    pub fn webkit_web_view_reload(view: Object);
    pub fn webkit_web_view_stop_loading(view: Object);
}

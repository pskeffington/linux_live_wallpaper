use anyhow::{bail, Context, Result};
use clap::Parser;
use gtk::gio::prelude::*;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void, CString};
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use webkit::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DesktopBackend {
    Wayland,
    X11,
}

thread_local! {
    static GLOBAL_SHORTCUT_SESSION: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[link(name = "gtk-4")]
unsafe extern "C" {
    fn gdk_x11_surface_get_xid(surface: *mut c_void) -> c_ulong;
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
    fn XInternAtom(display: *mut c_void, name: *const c_char, only_if_exists: c_int) -> c_ulong;
    fn XChangeProperty(
        display: *mut c_void,
        window: c_ulong,
        property: c_ulong,
        property_type: c_ulong,
        format: c_int,
        mode: c_int,
        data: *const c_uchar,
        element_count: c_int,
    ) -> c_int;
    fn XMoveResizeWindow(
        display: *mut c_void,
        window: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XDefaultRootWindow(display: *mut c_void) -> c_ulong;
    fn XSendEvent(
        display: *mut c_void,
        window: c_ulong,
        propagate: c_int,
        event_mask: c_long,
        event: *mut XEvent,
    ) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
}

#[repr(C)]
#[derive(Clone, Copy)]
union XClientMessageData {
    bytes: [c_char; 20],
    shorts: [i16; 10],
    longs: [c_long; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XClientMessageEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    message_type: c_ulong,
    format: c_int,
    data: XClientMessageData,
}

#[repr(C)]
union XEvent {
    client: XClientMessageEvent,
    padding: [c_long; 24],
}

#[derive(Clone, Debug)]
struct SourceSettings {
    title: Option<String>,
    invert_colors: bool,
    mute_audio: bool,
    transparent_background: bool,
    zoom: f64,
    opacity: f64,
    reload_seconds: u32,
    custom_css: Option<String>,
    custom_js: Option<String>,
    user_agent: Option<String>,
    monitor_connector: Option<String>,
}

#[derive(Debug, Parser)]
#[command(name = "linux-live-wallpaper", version, about)]
struct Args {
    /// URI command delivered by the desktop's registered scheme handler.
    #[arg(value_name = "URI")]
    uri: Option<String>,

    /// Website(s) to show as the live wallpaper. Repeat the option to add sources.
    #[arg(long = "url", value_name = "URL", num_args = 1..)]
    urls: Vec<String>,

    /// Add URL(s) to the persistent source list.
    #[arg(long = "add", value_name = "URL", num_args = 1..)]
    add: Vec<String>,

    /// Remove URL(s) from the persistent source list.
    #[arg(long = "remove", value_name = "URL", num_args = 1..)]
    remove: Vec<String>,

    /// Print the persistent source list and exit.
    #[arg(long)]
    list: bool,

    /// Use an alternate source-list file.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Print available displays with their zero-based GDK indexes and exit.
    #[arg(long)]
    list_monitors: bool,

    /// Display index to use (zero-based, ordered by GDK).
    #[arg(long, value_name = "INDEX")]
    monitor: Option<u32>,

    /// Seconds between automatic switches. Zero disables rotation.
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..))]
    rotate_seconds: u32,

    /// Reload the current page every N seconds. Zero disables automatic reload.
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..))]
    reload_seconds: u32,

    /// Inject CSS from a file into each loaded page.
    #[arg(long, value_name = "PATH")]
    css_file: Option<PathBuf>,

    /// Inject JavaScript from a file into each loaded page at document start.
    #[arg(long, value_name = "PATH")]
    js_file: Option<PathBuf>,

    /// Invert page colors while retaining the original appearance of images and video.
    #[arg(long)]
    invert_colors: bool,

    /// Opacity for the complete wallpaper surface, from 0.0 (transparent) to 1.0 (opaque).
    #[arg(long, default_value = "1.0", value_name = "0.0..1.0")]
    opacity: String,

    /// Page zoom factor from 0.25 to 5.0.
    #[arg(long, default_value = "1.0", value_name = "0.25..5.0")]
    zoom: String,

    /// Trust self-signed TLS certificates for this host only (repeatable; host excludes port).
    #[arg(long = "allow-self-signed", value_name = "HOST", action = clap::ArgAction::Append)]
    allow_self_signed_hosts: Vec<String>,

    /// Custom HTTP User-Agent for loaded web pages.
    #[arg(long, value_name = "STRING")]
    user_agent: Option<String>,

    /// Request a transparent web and GTK window background (compositor support varies).
    #[arg(long)]
    transparent_background: bool,

    /// Hide the wallpaper while a Linux battery reports discharging.
    #[arg(long)]
    deactivate_on_battery: bool,

    /// Run without the native controller window (intended for session autostart).
    #[arg(long)]
    background: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.list_monitors {
        let app = Application::builder()
            .application_id("io.github.pskeffington.LinuxLiveWallpaper")
            .build();
        app.connect_activate(|app| {
            match gtk::gdk::Display::default() {
                Some(display) => {
                    let monitors = display.monitors();
                    for index in 0..monitors.n_items() {
                        if let Some(monitor) = monitors
                            .item(index)
                            .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
                        {
                            let connector = monitor.connector().unwrap_or_default();
                            let model = monitor.model().unwrap_or_default();
                            let geometry = monitor.geometry();
                            println!(
                                "{index}: {} {} ({}x{} at {},{})",
                                connector,
                                model,
                                geometry.width(),
                                geometry.height(),
                                geometry.x(),
                                geometry.y()
                            );
                        }
                    }
                }
                None => eprintln!("No GDK display is available."),
            }
            app.quit();
        });
        app.run_with_args(&["linux-live-wallpaper"]);
        return Ok(());
    }

    let config_path = args
        .config
        .clone()
        .map(Ok)
        .unwrap_or_else(default_config_path)?;
    let mut saved_sources = load_sources(&config_path)?;

    if args.list {
        for source in &saved_sources {
            println!("{source}");
        }
        return Ok(());
    }

    for source in &args.add {
        if !is_supported_url(source) {
            bail!("unsupported URL scheme in --add: {source}");
        }
        if !saved_sources.contains(source) {
            saved_sources.push(source.clone());
        }
    }
    for source in &args.remove {
        saved_sources.retain(|saved| saved != source);
    }

    if !args.add.is_empty() || !args.remove.is_empty() {
        save_sources(&config_path, &saved_sources)?;
    }

    // Source management commands do not start another wallpaper instance unless
    // the caller also supplied an explicit --url.
    if args.urls.is_empty() && (!args.add.is_empty() || !args.remove.is_empty()) {
        return Ok(());
    }

    let restore_saved_source = args.urls.is_empty();
    let urls = if args.urls.is_empty() {
        if saved_sources.is_empty() {
            bail!(
                "No wallpaper sources configured. Add one with --add URL or start with --url URL."
            );
        }
        saved_sources
    } else {
        args.urls
    };

    if urls.iter().any(|url| !is_supported_url(url)) {
        bail!("only http://, https:// and file:// wallpaper URLs are supported");
    }

    let opacity = parse_opacity(&args.opacity)?;
    let zoom = parse_zoom(&args.zoom)?;
    let allow_self_signed_hosts: Vec<String> = args
        .allow_self_signed_hosts
        .iter()
        .map(|host| {
            normalize_tls_host(host)
                .with_context(|| format!("invalid host for --allow-self-signed: {host}"))
        })
        .collect::<Result<_>>()?;
    let user_agent = args.user_agent;
    let custom_css = read_optional_file(args.css_file.as_ref())?;
    let custom_js = read_optional_file(args.js_file.as_ref())?;
    let monitor = args.monitor;
    let rotate_seconds = args.rotate_seconds;
    let reload_seconds = args.reload_seconds;
    let invert_colors = args.invert_colors;
    let transparent_background = args.transparent_background;
    let deactivate_on_battery = args.deactivate_on_battery;
    let background = args.background;
    let startup_error = Rc::new(RefCell::new(None::<String>));

    let app = Application::builder()
        .application_id("io.github.pskeffington.LinuxLiveWallpaper")
        .flags(gtk::gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    let config_file = config_path.clone();
    let activation_error = startup_error.clone();
    let controller_window = Rc::new(RefCell::new(None::<ApplicationWindow>));
    let controller_slot = controller_window.clone();
    let open_slot = controller_window.clone();
    app.connect_open(move |app, files, _hint| {
        if open_slot.borrow().is_none() {
            app.activate();
        }
        let Some(file) = files.first() else {
            return;
        };
        let uri = file.uri();
        if let Err(error) = dispatch_app_uri(app, &uri) {
            eprintln!("Could not handle application URI: {error:#}");
        }
    });
    app.connect_activate(move |app| {
        if let Some(controller) = controller_slot.borrow().as_ref() {
            controller.present();
            return;
        }
        match build_wallpaper(
            app,
            &urls,
            config_file.clone(),
            monitor,
            rotate_seconds,
            reload_seconds,
            opacity,
            zoom,
            user_agent.as_deref(),
            &allow_self_signed_hosts,
            invert_colors,
            transparent_background,
            deactivate_on_battery,
            background,
            restore_saved_source,
            &custom_css,
            &custom_js,
        ) {
            Ok(controller) => *controller_slot.borrow_mut() = Some(controller),
            Err(error) => {
                let message = format!("Could not create wallpaper surface: {error:#}");
                eprintln!("{message}");
                *activation_error.borrow_mut() = Some(message);
                app.quit();
            }
        }
    });
    let mut run_args = vec!["linux-live-wallpaper".to_owned()];
    if let Some(uri) = args.uri {
        run_args.push(uri);
    }
    app.run_with_args(&run_args);
    if let Some(error) = startup_error.borrow_mut().take() {
        bail!(error);
    }
    Ok(())
}

fn monitor_at(display: &gtk::gdk::Display, index: u32) -> Option<gtk::gdk::Monitor> {
    display
        .monitors()
        .item(index)
        .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
}

fn desktop_backend(display: &gtk::gdk::Display) -> Result<DesktopBackend> {
    let display_type = display.type_().name();
    if display_type.contains("Wayland") {
        Ok(DesktopBackend::Wayland)
    } else if display_type.contains("X11") {
        Ok(DesktopBackend::X11)
    } else {
        bail!("unsupported GTK display backend: {display_type}");
    }
}

fn configure_x11_desktop_window(
    window: &ApplicationWindow,
    monitor: &gtk::gdk::Monitor,
) -> Result<()> {
    let Some(surface) = window.surface() else {
        bail!("X11 wallpaper surface has not been realized");
    };
    let x_display = unsafe { XOpenDisplay(std::ptr::null()) };
    if x_display.is_null() {
        bail!("could not connect to the X11 display");
    }
    let surface_ptr: *mut gtk::gdk::ffi::GdkSurface = surface.to_glib_none().0;
    let xid = unsafe { gdk_x11_surface_get_xid(surface_ptr.cast()) };
    if xid == 0 {
        unsafe { XCloseDisplay(x_display) };
        bail!("GDK did not provide an X11 window ID");
    }
    let atom = |name: &str| {
        let name = CString::new(name).expect("X11 atom names contain no NUL bytes");
        unsafe { XInternAtom(x_display, name.as_ptr(), 0) }
    };
    let atom_type = atom("ATOM");
    let desktop_type = atom("_NET_WM_WINDOW_TYPE_DESKTOP");
    let window_type_property = atom("_NET_WM_WINDOW_TYPE");
    let window_types = [desktop_type];
    unsafe {
        XChangeProperty(
            x_display,
            xid,
            window_type_property,
            atom_type,
            32,
            0,
            window_types.as_ptr().cast(),
            window_types.len() as c_int,
        );
    }

    let state_property = atom("_NET_WM_STATE");
    let states = [
        atom("_NET_WM_STATE_BELOW"),
        atom("_NET_WM_STATE_STICKY"),
        atom("_NET_WM_STATE_SKIP_TASKBAR"),
        atom("_NET_WM_STATE_SKIP_PAGER"),
    ];
    unsafe {
        XChangeProperty(
            x_display,
            xid,
            state_property,
            atom_type,
            32,
            0,
            states.as_ptr().cast(),
            states.len() as c_int,
        );
    }
    for state_pair in states.chunks(2) {
        let mut event = XEvent { padding: [0; 24] };
        event.client = XClientMessageEvent {
            type_: 33,
            serial: 0,
            send_event: 1,
            display: x_display,
            window: xid,
            message_type: state_property,
            format: 32,
            data: XClientMessageData {
                longs: [1, state_pair[0] as c_long, state_pair[1] as c_long, 1, 0],
            },
        };
        unsafe {
            XSendEvent(
                x_display,
                XDefaultRootWindow(x_display),
                0,
                (1 << 20) | (1 << 19),
                &mut event,
            );
        }
    }
    let geometry = monitor.geometry();
    unsafe {
        XMoveResizeWindow(
            x_display,
            xid,
            geometry.x(),
            geometry.y(),
            geometry.width().max(1) as c_uint,
            geometry.height().max(1) as c_uint,
        );
        XFlush(x_display);
        XCloseDisplay(x_display);
    }
    Ok(())
}

fn dispatch_app_uri(app: &Application, uri: &str) -> Result<()> {
    let parsed = gtk::glib::Uri::parse(uri, gtk::glib::UriFlags::NONE)
        .context("invalid linux-live-wallpaper URI")?;
    if !parsed.scheme().eq_ignore_ascii_case("linux-live-wallpaper") {
        bail!("unsupported application URI scheme");
    }
    let command = parsed
        .host()
        .map(|host| host.to_string())
        .unwrap_or_else(|| parsed.path().trim_start_matches('/').to_owned());
    let params = parse_uri_query(parsed.query().as_deref().unwrap_or(""))?;
    match command.as_str() {
        "reload"
        | "next"
        | "previous"
        | "random"
        | "toggle-browsing-mode"
        | "toggle-pause"
        | "show-controller"
        | "quit" => {
            if !params.is_empty() {
                bail!("{command} does not accept query parameters");
            }
            app.activate_action(&command, None);
        }
        "add" => {
            if params
                .keys()
                .any(|key| !matches!(key.as_str(), "url" | "urlhex" | "title"))
            {
                bail!("add accepts only url or urlhex and optional title parameters");
            }
            if params.contains_key("url") == params.contains_key("urlhex") {
                bail!("add requires exactly one url or urlhex parameter");
            }
            let decoded_url;
            let url = if let Some(encoded) = params.get("urlhex") {
                decoded_url = decode_hex(encoded)?;
                &decoded_url
            } else {
                params.get("url").context("add requires a url parameter")?
            };
            if !is_supported_url(url) {
                bail!("add requires an http://, https:// or file:// URL");
            }
            let title = params.get("title").map(String::as_str).unwrap_or("");
            app.activate_action("add-website", Some(&(url, title).to_variant()));
        }
        "set-current-website" => {
            if params.keys().any(|key| key != "url") {
                bail!("set-current-website accepts only a url parameter");
            }
            let url = params
                .get("url")
                .context("set-current-website requires a url parameter")?;
            if !is_supported_url(url) {
                bail!("set-current-website requires an http://, https:// or file:// URL");
            }
            app.activate_action("set-current-website", Some(&(url,).to_variant()));
        }
        _ => bail!("unknown application URI command: {command}"),
    }
    Ok(())
}

fn parse_uri_query(query: &str) -> Result<HashMap<String, String>> {
    let mut params = HashMap::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(key)?;
        let value = percent_decode(value)?.replace('+', " ");
        if params.insert(key.clone(), value).is_some() {
            bail!("duplicate URI parameter: {key}");
        }
    }
    Ok(params)
}

fn percent_decode(value: &str) -> Result<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes
                .get(index + 1..index + 3)
                .context("incomplete percent escape in URI parameter")?;
            let hex = std::str::from_utf8(hex).context("invalid percent escape")?;
            decoded.push(u8::from_str_radix(hex, 16).context("invalid percent escape")?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).context("URI parameter is not valid UTF-8")
}

fn register_status_notifier_item(
    controller: &ApplicationWindow,
    visible: &Rc<Cell<bool>>,
    application: &Application,
) -> Result<gtk::gio::DBusConnection> {
    const ITEM_XML: &str = r#"<node>
      <interface name="org.kde.StatusNotifierItem">
        <method name="ProvideXdgActivationToken"><arg name="token" type="s" direction="in"/></method>
        <method name="ContextMenu"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
        <method name="Activate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
        <method name="SecondaryActivate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
        <method name="Scroll"><arg name="delta" type="i" direction="in"/><arg name="orientation" type="s" direction="in"/></method>
        <property name="Category" type="s" access="read"/>
        <property name="Id" type="s" access="read"/>
        <property name="Title" type="s" access="read"/>
        <property name="Status" type="s" access="read"/>
        <property name="WindowId" type="i" access="read"/>
        <property name="IconThemePath" type="s" access="read"/>
        <property name="Menu" type="o" access="read"/>
        <property name="ItemIsMenu" type="b" access="read"/>
        <property name="IconName" type="s" access="read"/>
        <property name="IconPixmap" type="a(iiay)" access="read"/>
        <property name="OverlayIconName" type="s" access="read"/>
        <property name="OverlayIconPixmap" type="a(iiay)" access="read"/>
        <property name="AttentionIconName" type="s" access="read"/>
        <property name="AttentionIconPixmap" type="a(iiay)" access="read"/>
        <property name="AttentionMovieName" type="s" access="read"/>
        <property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
      </interface>
    </node>"#;
    const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
    const ITEM_PATH: &str = "/StatusNotifierItem";
    let connection =
        gtk::gio::bus_get_sync(gtk::gio::BusType::Session, None::<&gtk::gio::Cancellable>)?;
    let node = gtk::gio::DBusNodeInfo::for_xml(ITEM_XML)?;
    let interface = node
        .lookup_interface(ITEM_INTERFACE)
        .context("StatusNotifierItem interface is missing")?;
    let controller = controller.clone();
    let menu_controller = controller.clone();
    let menu_application = application.clone();
    let icon_visible = visible.clone();
    connection
        .register_object(ITEM_PATH, &interface)
        .method_call(move |_, _, _, _, method, _, invocation| {
            match method {
                "Activate" => controller.present(),
                "ContextMenu" => controller.present(),
                "SecondaryActivate" => {
                    if controller.is_visible() {
                        controller.set_visible(false);
                    } else {
                        controller.present();
                    }
                }
                "Scroll" | "ProvideXdgActivationToken" => {}
                _ => eprintln!("Unknown StatusNotifierItem method: {method}"),
            }
            invocation.return_value(Some(&().to_variant()));
        })
        .property(move |_, _, _, _, name| match name {
            "Category" => "Application".to_variant(),
            "Id" => "linux-live-wallpaper".to_variant(),
            "Title" => "Linux Live Wallpaper".to_variant(),
            "Status" => if icon_visible.get() {
                "Active"
            } else {
                "Passive"
            }
            .to_variant(),
            "WindowId" => 0i32.to_variant(),
            "IconThemePath" => "".to_variant(),
            "Menu" => gtk::glib::Variant::parse(
                Some(gtk::glib::VariantTy::new("o").expect("valid object-path variant type")),
                "'/MenuBar'",
            )
            .expect("valid DBusMenu object path"),
            "ItemIsMenu" => false.to_variant(),
            "IconName" => "io.github.pskeffington.LinuxLiveWallpaper".to_variant(),
            "IconPixmap" | "OverlayIconPixmap" | "AttentionIconPixmap" => {
                gtk::glib::Variant::parse(
                    Some(
                        gtk::glib::VariantTy::new("a(iiay)")
                            .expect("valid icon-pixmap variant type"),
                    ),
                    "[]",
                )
                .expect("valid empty icon pixmap")
            }
            "OverlayIconName" | "AttentionIconName" | "AttentionMovieName" => "".to_variant(),
            "ToolTip" => gtk::glib::Variant::parse(
                Some(
                    gtk::glib::VariantTy::new("(sa(iiay)ss)").expect("valid tooltip variant type"),
                ),
                "('', [], 'Linux Live Wallpaper', 'Click to open the wallpaper controller')",
            )
            .expect("valid tray icon tooltip"),
            _ => "".to_variant(),
        })
        .build()?;

    const MENU_XML: &str = r#"<node>
      <interface name="com.canonical.dbusmenu">
        <method name="GetLayout">
          <arg name="parentId" type="i" direction="in"/>
          <arg name="recursionDepth" type="i" direction="in"/>
          <arg name="propertyNames" type="as" direction="in"/>
          <arg name="revision" type="u" direction="out"/>
          <arg name="layout" type="(ia{sv}av)" direction="out"/>
        </method>
        <method name="GetGroupProperties">
          <arg name="ids" type="ai" direction="in"/>
          <arg name="propertyNames" type="as" direction="in"/>
          <arg name="properties" type="a(ia{sv})" direction="out"/>
        </method>
        <method name="GetProperty">
          <arg name="id" type="i" direction="in"/>
          <arg name="name" type="s" direction="in"/>
          <arg name="value" type="v" direction="out"/>
        </method>
        <method name="Event">
          <arg name="id" type="i" direction="in"/>
          <arg name="eventId" type="s" direction="in"/>
          <arg name="data" type="v" direction="in"/>
          <arg name="timestamp" type="u" direction="in"/>
        </method>
        <method name="EventGroup">
          <arg name="events" type="a(isvu)" direction="in"/>
          <arg name="idErrors" type="ai" direction="out"/>
        </method>
        <method name="AboutToShow">
          <arg name="id" type="i" direction="in"/>
          <arg name="needUpdate" type="b" direction="out"/>
        </method>
        <method name="AboutToShowGroup">
          <arg name="ids" type="ai" direction="in"/>
          <arg name="updatesNeeded" type="ai" direction="out"/>
          <arg name="idErrors" type="ai" direction="out"/>
        </method>
        <property name="Version" type="u" access="read"/>
        <property name="TextDirection" type="s" access="read"/>
        <property name="Status" type="s" access="read"/>
        <property name="IconThemePath" type="as" access="read"/>
      </interface>
    </node>"#;
    let menu_node = gtk::gio::DBusNodeInfo::for_xml(MENU_XML)?;
    let menu_interface = menu_node
        .lookup_interface("com.canonical.dbusmenu")
        .context("DBusMenu interface is missing")?;
    connection
        .register_object("/MenuBar", &menu_interface)
        .method_call(move |_, _, _, _, method, parameters, invocation| {
            let empty_ids: Vec<i32> = Vec::new();
            match method {
                "GetLayout" => {
                    let Some((parent_id, depth, property_names)) =
                        parameters.get::<(i32, i32, Vec<String>)>()
                    else {
                        invocation.return_dbus_error(
                            "com.canonical.dbusmenu.Error.InvalidArguments",
                            "GetLayout expects parent ID, recursion depth, and property names",
                        );
                        return;
                    };
                    let layout = tray_menu_layout(parent_id, depth, &property_names);
                    invocation.return_value(Some(&gtk::glib::Variant::tuple_from_iter([
                        1u32.to_variant(),
                        layout,
                    ])));
                }
                "GetGroupProperties" => {
                    let Some((ids, property_names)) = parameters.get::<(Vec<i32>, Vec<String>)>()
                    else {
                        invocation.return_dbus_error(
                            "com.canonical.dbusmenu.Error.InvalidArguments",
                            "GetGroupProperties expects item IDs and property names",
                        );
                        return;
                    };
                    let properties: Vec<(i32, HashMap<String, gtk::glib::Variant>)> = ids
                        .into_iter()
                        .filter_map(|id| {
                            let properties = tray_menu_properties(id, &property_names)?
                                .get::<HashMap<String, gtk::glib::Variant>>()?;
                            Some((id, properties))
                        })
                        .collect();
                    invocation.return_value(Some(&(properties,).to_variant()));
                }
                "GetProperty" => {
                    let Some((id, name)) = parameters.get::<(i32, String)>() else {
                        invocation.return_dbus_error(
                            "com.canonical.dbusmenu.Error.InvalidArguments",
                            "GetProperty expects an item ID and property name",
                        );
                        return;
                    };
                    let Some(value) = tray_menu_properties(id, std::slice::from_ref(&name))
                        .and_then(|properties| {
                            properties
                                .get::<HashMap<String, gtk::glib::Variant>>()?
                                .remove(&name)
                        })
                    else {
                        invocation.return_dbus_error(
                            "com.canonical.dbusmenu.Error.NotFound",
                            "Unknown menu item or property",
                        );
                        return;
                    };
                    invocation.return_value(Some(&(value,).to_variant()));
                }
                "Event" => {
                    if let Some((id, event, _, _)) =
                        parameters.get::<(i32, String, gtk::glib::Variant, u32)>()
                    {
                        if event == "clicked" {
                            match id {
                                1 => menu_controller.present(),
                                2 => menu_application.quit(),
                                _ => {}
                            }
                        }
                    }
                    invocation.return_value(Some(&().to_variant()));
                }
                "EventGroup" => {
                    let errors = parameters
                        .get::<(Vec<(i32, String, gtk::glib::Variant, u32)>,)>()
                        .map(|(events,)| {
                            events
                                .into_iter()
                                .filter_map(|(id, event, _, _)| {
                                    if event == "clicked" && (id == 1 || id == 2) {
                                        match id {
                                            1 => menu_controller.present(),
                                            2 => menu_application.quit(),
                                            _ => {}
                                        }
                                        None
                                    } else if id == 1 || id == 2 {
                                        None
                                    } else {
                                        Some(id)
                                    }
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    invocation.return_value(Some(&(errors,).to_variant()));
                }
                "AboutToShow" => {
                    invocation.return_value(Some(&(false,).to_variant()));
                }
                "AboutToShowGroup" => {
                    if parameters.get::<(Vec<i32>,)>().is_none() {
                        invocation.return_dbus_error(
                            "com.canonical.dbusmenu.Error.InvalidArguments",
                            "AboutToShowGroup expects item IDs",
                        );
                        return;
                    }
                    invocation.return_value(Some(&(empty_ids.clone(), empty_ids).to_variant()));
                }
                _ => invocation.return_dbus_error(
                    "com.canonical.dbusmenu.Error.UnknownMethod",
                    "Unsupported DBusMenu method",
                ),
            }
        })
        .property(|_, _, _, _, name| match name {
            "Version" => 3u32.to_variant(),
            "TextDirection" => "ltr".to_variant(),
            "Status" => "normal".to_variant(),
            "IconThemePath" => Vec::<String>::new().to_variant(),
            _ => gtk::glib::Variant::from_variant(&().to_variant()),
        })
        .build()?;

    let item_path = (ITEM_PATH,).to_variant();
    connection.call_sync(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
        "RegisterStatusNotifierItem",
        Some(&item_path),
        None,
        gtk::gio::DBusCallFlags::NONE,
        1_500,
        None::<&gtk::gio::Cancellable>,
    )?;
    Ok(connection)
}

fn tray_menu_properties(id: i32, requested: &[String]) -> Option<gtk::glib::Variant> {
    let mut properties = HashMap::new();
    match id {
        0 => {
            properties.insert("children-display".to_owned(), "submenu".to_variant());
        }
        1 => {
            properties.insert("label".to_owned(), "Open Controller".to_variant());
            properties.insert("enabled".to_owned(), true.to_variant());
            properties.insert("visible".to_owned(), true.to_variant());
        }
        2 => {
            properties.insert("label".to_owned(), "Quit Wallpaper".to_variant());
            properties.insert("enabled".to_owned(), true.to_variant());
            properties.insert("visible".to_owned(), true.to_variant());
        }
        _ => return None,
    }
    let properties = if requested.is_empty() {
        properties
    } else {
        properties
            .into_iter()
            .filter(|(name, _)| requested.contains(name))
            .collect()
    };
    Some(properties.to_variant())
}

fn tray_menu_layout(parent_id: i32, depth: i32, requested: &[String]) -> gtk::glib::Variant {
    let properties = tray_menu_properties(parent_id, requested)
        .unwrap_or_else(|| HashMap::<String, gtk::glib::Variant>::new().to_variant());
    let children: Vec<gtk::glib::Variant> = if parent_id == 0 && depth != 0 {
        [1, 2]
            .into_iter()
            .filter_map(|id| {
                Some(gtk::glib::Variant::tuple_from_iter([
                    id.to_variant(),
                    tray_menu_properties(id, requested)?,
                    Vec::<gtk::glib::Variant>::new().to_variant(),
                ]))
            })
            .collect()
    } else {
        Vec::new()
    };
    gtk::glib::Variant::tuple_from_iter([parent_id.to_variant(), properties, children.to_variant()])
}

fn set_tray_icon_visible(connection: &gtk::gio::DBusConnection, visible: bool) -> Result<()> {
    let mut changed = HashMap::new();
    changed.insert(
        "Status".to_owned(),
        (if visible { "Active" } else { "Passive" }).to_variant(),
    );
    let signal = gtk::glib::Variant::tuple_from_iter([
        "org.kde.StatusNotifierItem".to_variant(),
        changed.to_variant(),
        Vec::<String>::new().to_variant(),
    ]);
    connection.emit_signal(
        None,
        "/StatusNotifierItem",
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        Some(&signal),
    )?;
    Ok(())
}

fn wait_for_portal_response(
    connection: &gtk::gio::DBusConnection,
    request_path: &str,
) -> Result<(u32, gtk::glib::Variant)> {
    let main_loop = gtk::glib::MainLoop::new(None, false);
    let response = Rc::new(RefCell::new(None::<(u32, gtk::glib::Variant)>));
    let response_slot = response.clone();
    let loop_slot = main_loop.clone();
    let timed_out = Rc::new(Cell::new(false));
    let timeout_flag = timed_out.clone();
    let timeout_loop = main_loop.clone();
    let timeout_source = gtk::glib::timeout_add_seconds_local(120, move || {
        timeout_flag.set(true);
        timeout_loop.quit();
        gtk::glib::ControlFlow::Break
    });
    let subscription = connection.signal_subscribe(
        Some("org.freedesktop.portal.Desktop"),
        Some("org.freedesktop.portal.Request"),
        Some("Response"),
        Some(request_path),
        None,
        gtk::gio::DBusSignalFlags::NONE,
        move |_, _, _, _, _, parameters| {
            let code = parameters.child_value(0).get::<u32>().unwrap_or(2);
            let results = parameters.child_value(1);
            *response_slot.borrow_mut() = Some((code, results));
            loop_slot.quit();
        },
    );
    main_loop.run();
    if !timed_out.get() {
        timeout_source.remove();
    }
    connection.signal_unsubscribe(subscription);
    if timed_out.get() {
        bail!("timed out waiting for the desktop shortcut portal");
    }
    let result = response
        .borrow_mut()
        .take()
        .context("shortcut portal closed without a response");
    result
}

fn configure_global_shortcuts(
    app: &Application,
    connection: &gtk::gio::DBusConnection,
) -> Result<()> {
    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
    const INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
    if let Some(session_handle) = GLOBAL_SHORTCUT_SESSION.with(|session| session.borrow().clone()) {
        let configure_parameters = gtk::glib::Variant::tuple_from_iter([
            session_handle.to_variant(),
            "".to_variant(),
            HashMap::<String, gtk::glib::Variant>::new().to_variant(),
        ]);
        connection.call_sync(
            Some(DESTINATION),
            OBJECT_PATH,
            INTERFACE,
            "ConfigureShortcuts",
            Some(&configure_parameters),
            None,
            gtk::gio::DBusCallFlags::NONE,
            5_000,
            None::<&gtk::gio::Cancellable>,
        )?;
        return Ok(());
    }
    let request_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before Unix epoch")?
        .as_nanos();
    let mut create_options = HashMap::new();
    create_options.insert(
        "handle_token".to_owned(),
        format!("llw_create_{}_{}", std::process::id(), request_id).to_variant(),
    );
    create_options.insert(
        "session_handle_token".to_owned(),
        format!("llw_session_{}_{}", std::process::id(), request_id).to_variant(),
    );
    let create_parameters = gtk::glib::Variant::tuple_from_iter([create_options.to_variant()]);
    let create_reply = connection.call_sync(
        Some(DESTINATION),
        OBJECT_PATH,
        INTERFACE,
        "CreateSession",
        Some(&create_parameters),
        Some(gtk::glib::VariantTy::new("(o)")?),
        gtk::gio::DBusCallFlags::NONE,
        5_000,
        None::<&gtk::gio::Cancellable>,
    )?;
    let create_request = create_reply
        .child_value(0)
        .str()
        .context("portal returned an invalid CreateSession request path")?
        .to_owned();
    let (response_code, create_results) = wait_for_portal_response(connection, &create_request)?;
    if response_code != 0 {
        bail!("shortcut portal session request was cancelled (response {response_code})");
    }
    let results = create_results
        .get::<HashMap<String, gtk::glib::Variant>>()
        .context("portal returned invalid CreateSession results")?;
    let session_handle = results
        .get("session_handle")
        .and_then(gtk::glib::Variant::str)
        .context("shortcut portal did not return a session handle")?
        .to_owned();

    let mut shortcut_items = Vec::new();
    for (id, description, trigger) in [
        ("reload", "Reload the wallpaper website", "CTRL+ALT+R"),
        ("previous", "Show the previous website", "CTRL+ALT+LEFT"),
        ("next", "Show the next website", "CTRL+ALT+RIGHT"),
        ("random", "Show a random website", "CTRL+ALT+SHIFT+R"),
        (
            "toggle-browsing-mode",
            "Toggle wallpaper browsing mode",
            "CTRL+ALT+B",
        ),
        (
            "toggle-pause",
            "Pause or resume the wallpaper",
            "CTRL+ALT+P",
        ),
    ] {
        let mut properties = HashMap::new();
        properties.insert("description".to_owned(), description.to_variant());
        properties.insert("preferred_trigger".to_owned(), trigger.to_variant());
        shortcut_items.push(gtk::glib::Variant::tuple_from_iter([
            id.to_variant(),
            properties.to_variant(),
        ]));
    }
    let shortcuts = gtk::glib::Variant::array_from_iter_with_type(
        gtk::glib::VariantTy::new("(sa{sv})")?,
        shortcut_items,
    );
    let mut bind_options = HashMap::new();
    bind_options.insert(
        "handle_token".to_owned(),
        format!("llw_bind_{}_{}", std::process::id(), request_id).to_variant(),
    );
    let bind_parameters = gtk::glib::Variant::tuple_from_iter([
        session_handle.to_variant(),
        shortcuts,
        "".to_variant(),
        bind_options.to_variant(),
    ]);
    let bind_reply = connection.call_sync(
        Some(DESTINATION),
        OBJECT_PATH,
        INTERFACE,
        "BindShortcuts",
        Some(&bind_parameters),
        Some(gtk::glib::VariantTy::new("(o)")?),
        gtk::gio::DBusCallFlags::NONE,
        5_000,
        None::<&gtk::gio::Cancellable>,
    )?;
    let bind_request = bind_reply
        .child_value(0)
        .str()
        .context("portal returned an invalid BindShortcuts request path")?
        .to_owned();
    let (response_code, _) = wait_for_portal_response(connection, &bind_request)?;
    if response_code != 0 {
        bail!("global shortcut assignment was cancelled (response {response_code})");
    }

    let app = app.clone();
    let session = session_handle.clone();
    connection.signal_subscribe(
        Some(DESTINATION),
        Some(INTERFACE),
        Some("Activated"),
        Some(OBJECT_PATH),
        None,
        gtk::gio::DBusSignalFlags::NONE,
        move |_, _, _, _, _, parameters| {
            if parameters.child_value(0).str() != Some(session.as_str()) {
                return;
            }
            let shortcut_id = parameters.child_value(1).str().map(str::to_owned);
            let Some(shortcut_id) = shortcut_id else {
                return;
            };
            app.activate_action(&shortcut_id, None);
        },
    );
    GLOBAL_SHORTCUT_SESSION.with(|session| *session.borrow_mut() = Some(session_handle));
    Ok(())
}

fn monitor_dimensions(monitor: &gtk::gdk::Monitor) -> (u32, u32) {
    let geometry = monitor.geometry();
    let scale_factor = monitor.scale_factor().max(1) as u32;
    (
        (geometry.width().max(1) as u32).saturating_mul(scale_factor),
        (geometry.height().max(1) as u32).saturating_mul(scale_factor),
    )
}

fn find_monitor_by_connector(
    display: &gtk::gdk::Display,
    connector: &str,
) -> Option<gtk::gdk::Monitor> {
    let monitors = display.monitors();
    (0..monitors.n_items()).find_map(|index| {
        let monitor = monitors
            .item(index)
            .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())?;
        (monitor.connector().as_deref() == Some(connector)).then_some(monitor)
    })
}

fn default_config_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(path)
            .join("linux-live-wallpaper")
            .join("sources.txt"));
    }

    let home = std::env::var_os("HOME").context("HOME is not set and XDG_CONFIG_HOME is unset")?;
    Ok(PathBuf::from(home)
        .join(".config")
        .join("linux-live-wallpaper")
        .join("sources.txt"))
}

fn load_sources(path: &PathBuf) -> Result<Vec<String>> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(contents
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}

fn save_sources(path: &Path, sources: &[String]) -> Result<()> {
    let parent = path
        .parent()
        .context("source-list path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    let mut contents = sources.join("\n");
    if !contents.is_empty() {
        contents.push('\n');
    }
    write_private_config(path, contents.as_bytes())
}

fn load_browsing_mode(path: &Path) -> Result<bool> {
    match fs::read_to_string(path) {
        Ok(value) => Ok(value.trim() == "enabled"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}

fn save_browsing_mode(path: &Path, enabled: bool) -> Result<()> {
    let parent = path
        .parent()
        .context("browsing-mode path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    write_private_config(path, if enabled { b"enabled\n" } else { b"disabled\n" })
}

fn load_active_source_index(path: &Path, sources: &[String]) -> Result<usize> {
    let saved_source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => {
            return Err(error).with_context(|| format!("could not read {}", path.display()));
        }
    };
    let saved_source = saved_source.trim();
    Ok(sources
        .iter()
        .position(|source| source == saved_source)
        .unwrap_or(0))
}

fn save_active_source(path: &Path, source: &str) -> Result<()> {
    let parent = path
        .parent()
        .context("active-source path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    write_private_config(path, format!("{source}\n").as_bytes())
}

fn write_private_config(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("configuration path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    let file_name = path
        .file_name()
        .context("configuration path must have a file name")?
        .to_string_lossy();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before Unix epoch")?
        .as_nanos();
    let temporary = parent.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        timestamp
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary).with_context(|| {
        format!(
            "could not create private config file {}",
            temporary.display()
        )
    })?;
    let write_result = file
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .with_context(|| format!("could not write {}", temporary.display()));
    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error).with_context(|| format!("could not replace {}", path.display()));
    }
    Ok(())
}

fn random_source_index(current: usize, source_count: usize) -> usize {
    if source_count < 2 {
        return current;
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or_default();
    let mut value = seed ^ (current as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value ^= value >> 12;
    value ^= value << 25;
    value ^= value >> 27;
    let offset = (value.wrapping_mul(0x2545_F491_4F6C_DD1D) % (source_count as u64 - 1)) as usize;
    let current = current % source_count;
    if offset >= current {
        offset + 1
    } else {
        offset
    }
}

fn populate_source_list(
    list: &gtk::ListBox,
    sources: &[String],
    settings: &HashMap<String, SourceSettings>,
    selected_index: usize,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    for (index, source) in sources.iter().enumerate() {
        let label = gtk::Label::new(Some(
            settings
                .get(source)
                .and_then(|setting| setting.title.as_deref())
                .filter(|title| !title.is_empty())
                .unwrap_or(source),
        ));
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        label.set_margin_top(7);
        label.set_margin_bottom(7);
        label.set_margin_start(9);
        label.set_margin_end(9);
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&label));
        list.append(&row);
        if index == selected_index {
            list.select_row(Some(&row));
        }
    }
}

fn load_source_settings(
    path: &PathBuf,
    defaults: &SourceSettings,
) -> Result<HashMap<String, SourceSettings>> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("could not read {}", path.display()));
        }
    };
    let mut settings = HashMap::new();
    for (line_number, line) in contents.lines().enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        if !matches!(fields.len(), 3 | 4 | 7 | 8 | 9 | 10 | 11 | 12) {
            bail!(
                "invalid source settings at {}:{}",
                path.display(),
                line_number + 1
            );
        }
        let url = decode_hex(fields[0]).with_context(|| {
            format!(
                "invalid URL encoding at {}:{}",
                path.display(),
                line_number + 1
            )
        })?;
        let zoom = parse_zoom(fields[1]).with_context(|| {
            format!(
                "invalid zoom setting at {}:{}",
                path.display(),
                line_number + 1
            )
        })?;
        let (opacity, reload_field) = if matches!(fields.len(), 4 | 7 | 8 | 9 | 10 | 11 | 12) {
            (parse_opacity(fields[2])?, fields[3])
        } else {
            (defaults.opacity, fields[2])
        };
        let reload_seconds = reload_field.parse::<u32>().with_context(|| {
            format!(
                "invalid reload interval at {}:{}",
                path.display(),
                line_number + 1
            )
        })?;
        let mut source = defaults.clone();
        source.zoom = zoom;
        source.opacity = opacity;
        source.reload_seconds = reload_seconds;
        if matches!(fields.len(), 7..=12) {
            source.custom_css = decode_optional_hex(fields[4]).with_context(|| {
                format!(
                    "invalid CSS setting at {}:{}",
                    path.display(),
                    line_number + 1
                )
            })?;
            source.custom_js = decode_optional_hex(fields[5]).with_context(|| {
                format!(
                    "invalid JavaScript setting at {}:{}",
                    path.display(),
                    line_number + 1
                )
            })?;
            source.user_agent = decode_optional_hex(fields[6]).with_context(|| {
                format!(
                    "invalid user-agent setting at {}:{}",
                    path.display(),
                    line_number + 1
                )
            })?;
        }
        if matches!(fields.len(), 8..=12) {
            source.monitor_connector = decode_optional_hex(fields[7]).with_context(|| {
                format!(
                    "invalid monitor assignment at {}:{}",
                    path.display(),
                    line_number + 1
                )
            })?;
        }
        if matches!(fields.len(), 9..=12) {
            source.title = decode_optional_hex(fields[8]).with_context(|| {
                format!(
                    "invalid website title at {}:{}",
                    path.display(),
                    line_number + 1
                )
            })?;
        }
        if matches!(fields.len(), 10..=12) {
            source.invert_colors = match fields[9] {
                "0" => false,
                "1" => true,
                _ => bail!(
                    "invalid color inversion setting at {}:{}",
                    path.display(),
                    line_number + 1
                ),
            };
        }
        if matches!(fields.len(), 11 | 12) {
            source.mute_audio = match fields[10] {
                "0" => false,
                "1" => true,
                _ => bail!(
                    "invalid audio mute setting at {}:{}",
                    path.display(),
                    line_number + 1
                ),
            };
        }
        if fields.len() == 12 {
            source.transparent_background = match fields[11] {
                "0" => false,
                "1" => true,
                _ => bail!(
                    "invalid transparency setting at {}:{}",
                    path.display(),
                    line_number + 1
                ),
            };
        }
        settings.insert(url, source);
    }
    Ok(settings)
}

fn save_source_settings(path: &Path, settings: &HashMap<String, SourceSettings>) -> Result<()> {
    let parent = path
        .parent()
        .context("settings path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    let mut urls: Vec<_> = settings.keys().collect();
    urls.sort();
    let mut contents = String::new();
    for url in urls {
        let setting = &settings[url];
        contents.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            encode_hex(url.as_bytes()),
            setting.zoom,
            setting.opacity,
            setting.reload_seconds,
            encode_optional_hex(setting.custom_css.as_deref()),
            encode_optional_hex(setting.custom_js.as_deref()),
            encode_optional_hex(setting.user_agent.as_deref()),
            encode_optional_hex(setting.monitor_connector.as_deref()),
            encode_optional_hex(setting.title.as_deref()),
            if setting.invert_colors { 1 } else { 0 },
            if setting.mute_audio { 1 } else { 0 },
            if setting.transparent_background { 1 } else { 0 },
        ));
    }
    write_private_config(path, contents.as_bytes())
}

fn encode_optional_hex(value: Option<&str>) -> String {
    value
        .map(|value| encode_hex(value.as_bytes()))
        .unwrap_or_else(|| "-".to_owned())
}

fn decode_optional_hex(value: &str) -> Result<Option<String>> {
    if value == "-" {
        Ok(None)
    } else {
        decode_hex(value).map(Some)
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn decode_hex(encoded: &str) -> Result<String> {
    if encoded.len() % 2 != 0 {
        bail!("hex URL must contain pairs of digits");
    }
    let mut bytes = Vec::with_capacity(encoded.len() / 2);
    for pair in encoded.as_bytes().chunks_exact(2) {
        let digit = |byte: u8| -> Result<u8> {
            match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                b'A'..=b'F' => Ok(byte - b'A' + 10),
                _ => bail!("invalid hexadecimal digit"),
            }
        };
        bytes.push((digit(pair[0])? << 4) | digit(pair[1])?);
    }
    String::from_utf8(bytes).context("URL settings key is not valid UTF-8")
}

fn set_browsing_mode_class(view: &webkit::WebView, enabled: bool) {
    let enabled = if enabled { "true" } else { "false" };
    let script =
        format!("document.documentElement?.classList.toggle('plash-is-browsing-mode', {enabled});");
    view.evaluate_javascript(&script, None, None, None::<&gtk::gio::Cancellable>, |_| {});
}

fn apply_source_customizations(
    content_manager: &webkit::UserContentManager,
    base_css: &str,
    source: &SourceSettings,
    web_settings: &webkit::Settings,
) {
    content_manager.remove_all_style_sheets();
    let mut css = base_css.to_owned();
    if source.invert_colors {
        css.push_str(
            "\nhtml { filter: invert(1) hue-rotate(180deg) !important; }\nimg, video, canvas, picture, svg image { filter: invert(1) hue-rotate(180deg) !important; }\n",
        );
    }
    if let Some(source_css) = source.custom_css.as_deref() {
        css.push_str(source_css);
        css.push('\n');
    }
    let stylesheet = webkit::UserStyleSheet::new(
        &css,
        webkit::UserContentInjectedFrames::TopFrame,
        webkit::UserStyleLevel::User,
        &[],
        &[],
    );
    content_manager.add_style_sheet(&stylesheet);

    content_manager.remove_all_scripts();
    let plash_marker = webkit::UserScript::new(
        "document.documentElement?.classList.add('is-plash-app');",
        webkit::UserContentInjectedFrames::TopFrame,
        webkit::UserScriptInjectionTime::Start,
        &[],
        &[],
    );
    content_manager.add_script(&plash_marker);
    if let Some(source_js) = source
        .custom_js
        .as_deref()
        .filter(|script| !script.is_empty())
    {
        let script = webkit::UserScript::new(
            source_js,
            webkit::UserContentInjectedFrames::TopFrame,
            webkit::UserScriptInjectionTime::Start,
            &[],
            &[],
        );
        content_manager.add_script(&script);
    }
    web_settings.set_user_agent(source.user_agent.as_deref());
}

fn read_optional_file(path: Option<&PathBuf>) -> Result<Option<String>> {
    path.map(|path| {
        fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))
    })
    .transpose()
}

fn parse_opacity(value: &str) -> Result<f64> {
    let opacity: f64 = value
        .parse()
        .context("opacity must be a number from 0.0 to 1.0")?;
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        bail!("opacity must be between 0.0 and 1.0");
    }
    Ok(opacity)
}

fn parse_zoom(value: &str) -> Result<f64> {
    let zoom: f64 = value
        .parse()
        .context("zoom must be a number from 0.25 to 5.0")?;
    if !zoom.is_finite() || !(0.25..=5.0).contains(&zoom) {
        bail!("zoom must be between 0.25 and 5.0");
    }
    Ok(zoom)
}

fn normalize_tls_host(host: &str) -> Option<String> {
    let host = host.trim();
    if host.is_empty()
        || host.contains("://")
        || host.contains('/')
        || host.contains('@')
        || host.contains(':')
        || host.chars().any(char::is_whitespace)
    {
        return None;
    }
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if host.len() > 253
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || !label.as_bytes()[0].is_ascii_alphanumeric()
                || !label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return None;
    }
    Some(host)
}

fn is_supported_url(address: &str) -> bool {
    !address.chars().any(char::is_whitespace) && is_supported_navigation_uri(address)
}

fn is_supported_navigation_uri(address: &str) -> bool {
    let Ok(uri) = gtk::glib::Uri::parse(address, gtk::glib::UriFlags::NONE) else {
        return false;
    };
    if uri.userinfo().is_some() {
        return false;
    }
    match uri.scheme().to_ascii_lowercase().as_str() {
        "http" | "https" => uri.host().is_some_and(|host| !host.is_empty()),
        "file" => uri
            .host()
            .is_none_or(|host| host.is_empty() || host.eq_ignore_ascii_case("localhost")),
        _ => false,
    }
}

fn is_allowed_navigation_uri(address: &str, active_source: Option<&str>) -> bool {
    if !is_supported_navigation_uri(address) {
        return false;
    }
    let Ok(target) = gtk::glib::Uri::parse(address, gtk::glib::UriFlags::NONE) else {
        return false;
    };
    if !target.scheme().eq_ignore_ascii_case("file") {
        return true;
    }
    let Some(active_source) = active_source else {
        return false;
    };
    let Ok(source) = gtk::glib::Uri::parse(active_source, gtk::glib::UriFlags::NONE) else {
        return false;
    };
    let local_host = |host: Option<gtk::glib::GString>| {
        host.filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("localhost"))
    };
    target.scheme().eq_ignore_ascii_case("file")
        && source.scheme().eq_ignore_ascii_case("file")
        && local_host(target.host()) == local_host(source.host())
        && target.path() == source.path()
        && target.query() == source.query()
}

fn is_http_url(address: &str) -> bool {
    if !is_supported_navigation_uri(address) {
        return false;
    }
    let Ok(uri) = gtk::glib::Uri::parse(address, gtk::glib::UriFlags::NONE) else {
        return false;
    };
    matches!(uri.scheme().to_ascii_lowercase().as_str(), "http" | "https")
}

fn build_wallpaper(
    app: &Application,
    urls: &[String],
    config_path: PathBuf,
    monitor_index: Option<u32>,
    rotate_seconds: u32,
    reload_seconds: u32,
    opacity: f64,
    zoom: f64,
    user_agent: Option<&str>,
    allow_self_signed_hosts: &[String],
    invert_colors: bool,
    transparent_background: bool,
    deactivate_on_battery: bool,
    background: bool,
    restore_saved_source: bool,
    custom_css: &Option<String>,
    custom_js: &Option<String>,
) -> Result<ApplicationWindow> {
    if urls.is_empty() {
        bail!("at least one wallpaper URL is required");
    }

    let display = gtk::gdk::Display::default().context("no GDK display is available")?;
    let backend = desktop_backend(&display)?;
    let launch_monitor_index = monitor_index.unwrap_or(0);
    let launch_monitor = monitor_at(&display, launch_monitor_index)
        .with_context(|| format!("display index {launch_monitor_index} does not exist"))?;

    let settings_path = config_path.with_file_name("settings.tsv");
    let power_settings_path = config_path.with_file_name("power-settings.txt");
    let integration_settings_path = config_path.with_file_name("integration-settings.txt");
    let tray_settings_path = config_path.with_file_name("tray-icon.txt");
    let deactivate_on_battery = load_boolean_setting(&power_settings_path, deactivate_on_battery)?;
    let open_external_links = load_boolean_setting(&integration_settings_path, true)?;
    let show_tray_icon = load_boolean_setting(&tray_settings_path, true)?;
    let battery_deactivation_enabled = Rc::new(Cell::new(deactivate_on_battery));
    let external_links_in_browser = Rc::new(Cell::new(open_external_links));
    let tray_icon_visible = Rc::new(Cell::new(show_tray_icon));
    let wallpaper_paused = Rc::new(Cell::new(false));
    let active_source_path =
        Rc::new(restore_saved_source.then(|| config_path.with_file_name("active-source.txt")));
    let browsing_mode_path =
        Rc::new(restore_saved_source.then(|| config_path.with_file_name("browsing-mode.txt")));
    let initial_browsing_mode = match browsing_mode_path.as_ref().as_deref() {
        Some(path) => load_browsing_mode(path)?,
        None => false,
    };
    let initial_index = match active_source_path.as_ref().as_deref() {
        Some(path) => load_active_source_index(path, urls)?,
        None => 0,
    };
    let default_page_settings = SourceSettings {
        title: None,
        mute_audio: true,
        transparent_background,
        zoom,
        opacity,
        reload_seconds,
        custom_css: custom_css.clone(),
        custom_js: custom_js.clone(),
        user_agent: user_agent.map(str::to_owned),
        monitor_connector: None,
        invert_colors,
    };
    let mut loaded_settings = load_source_settings(&settings_path, &default_page_settings)?;
    for address in urls {
        loaded_settings
            .entry(address.clone())
            .or_insert_with(|| default_page_settings.clone());
    }
    let source_settings = Rc::new(RefCell::new(loaded_settings));
    let initial_settings = source_settings.borrow()[&urls[initial_index]].clone();
    let monitor = initial_settings
        .monitor_connector
        .as_deref()
        .and_then(|connector| find_monitor_by_connector(&display, connector))
        .unwrap_or_else(|| launch_monitor.clone());
    let selected_monitor = Rc::new(RefCell::new(Some(monitor.clone())));
    let screen_dimensions = Rc::new(Cell::new(monitor_dimensions(&monitor)));

    let content_manager = webkit::UserContentManager::new();
    let base_css = String::from(
        "html:has(body > img:only-child), html:has(body > img:only-child) body { width: 100%; height: 100%; margin: 0; padding: 0; overflow: hidden; }\nhtml:has(body > img:only-child) body > img:only-child { display: block !important; width: 100vw !important; height: 100vh !important; object-fit: cover !important; }\n",
    );
    let base_css = Rc::new(base_css);
    let web_settings = webkit::Settings::new();
    web_settings.set_enable_developer_extras(true);
    apply_source_customizations(
        &content_manager,
        &base_css,
        &initial_settings,
        &web_settings,
    );
    let network_session =
        webkit::NetworkSession::default().context("could not create a WebKit network session")?;
    network_session.set_tls_errors_policy(webkit::TLSErrorsPolicy::Fail);
    let webview = webkit::WebView::builder()
        .network_session(&network_session)
        .settings(&web_settings)
        .user_content_manager(&content_manager)
        .build();
    // JavaScript is needed for modern dashboard pages and the opt-in custom
    // script feature. Local files cannot read other file URLs or use file
    // origins to access network resources.
    web_settings.set_enable_javascript(true);
    web_settings.set_allow_file_access_from_file_urls(false);
    web_settings.set_allow_universal_access_from_file_urls(false);
    network_session.connect_download_started(|_, download| {
        download.cancel();
    });
    webview.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    webview.connect_enter_fullscreen(|_| true);
    if !allow_self_signed_hosts.is_empty() {
        let allowed_hosts = allow_self_signed_hosts.to_vec();
        let network_session = network_session.clone();
        webview.connect_load_failed_with_tls_errors(move |_, failing_uri, certificate, errors| {
            if errors != gtk::gio::TlsCertificateFlags::UNKNOWN_CA {
                return false;
            }
            let Ok(uri) = gtk::glib::Uri::parse(failing_uri, gtk::glib::UriFlags::NONE) else {
                return false;
            };
            let Some(host) = uri.host() else {
                return false;
            };
            let Some(host) = normalize_tls_host(host.as_str()) else {
                return false;
            };
            if allowed_hosts.iter().any(|allowed| allowed == &host) {
                network_session.allow_tls_certificate_for_host(certificate, &host);
                true
            } else {
                false
            }
        });
    }
    webview.set_opacity(source_settings.borrow()[&urls[initial_index]].opacity);
    webview.set_zoom_level(source_settings.borrow()[&urls[initial_index]].zoom);
    webview.set_background_color(&wallpaper_background(
        initial_settings.transparent_background,
    ));
    webview.set_is_muted(initial_settings.mute_audio);

    let sources = Rc::new(RefCell::new(urls.to_vec()));
    let current = Rc::new(Cell::new(initial_index));
    let browsing = Rc::new(Cell::new(initial_browsing_mode));
    let pending_source_title = Rc::new(RefCell::new(None::<String>));

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Linux Live Wallpaper")
        .child(&webview)
        .build();

    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "window.linux-live-wallpaper-transparent { background-color: transparent; }",
    );
    let display = gtk::gdk::Display::default().context("no GDK display is available")?;
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    set_wallpaper_transparency(&window, &webview, initial_settings.transparent_background);

    match backend {
        DesktopBackend::Wayland => {
            window.init_layer_shell();
            window.set_monitor(&monitor);
            window.set_namespace("linux-live-wallpaper");
            // Keep Plasma's desktop surface and icons above the web wallpaper.
            // Plasma needs a transparent wallpaper plugin selected to show this
            // background-layer surface through its desktop window.
            window.set_layer(Layer::Background);
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Bottom, true);
            window.set_anchor(Edge::Left, true);
            window.set_anchor(Edge::Right, true);
            window.set_keyboard_mode(KeyboardMode::None);
            window.set_exclusive_zone(-1);
        }
        DesktopBackend::X11 => {
            window.set_decorated(false);
            window.set_resizable(false);
            window.set_default_size(monitor.geometry().width(), monitor.geometry().height());
        }
    }
    gtk::prelude::WidgetExt::realize(&window);
    if backend == DesktopBackend::X11 {
        configure_x11_desktop_window(&window, &monitor)?;
    }
    window.present();
    if backend == DesktopBackend::X11 {
        configure_x11_desktop_window(&window, &monitor)?;
    }
    set_wallpaper_interactive(&window, false);

    let status = gtk::Label::new(Some(&sources.borrow()[initial_index]));
    status.set_wrap(true);
    status.set_xalign(0.0);
    webview.connect_decide_policy({
        let status = status.clone();
        let open_in_browser = external_links_in_browser.clone();
        let sources = sources.clone();
        let current = current.clone();
        move |_, decision, decision_type| {
            if decision_type == webkit::PolicyDecisionType::NewWindowAction {
                decision.ignore();
                status.set_text("Blocked a request to open a new window.");
                return true;
            }
            if decision_type == webkit::PolicyDecisionType::Response {
                if decision
                    .downcast_ref::<webkit::ResponsePolicyDecision>()
                    .is_some_and(|response| !response.is_mime_type_supported())
                {
                    decision.ignore();
                    status.set_text("Blocked a download that this wallpaper cannot manage.");
                    return true;
                }
                return false;
            }
            if decision_type != webkit::PolicyDecisionType::NavigationAction {
                return false;
            }
            let Some(navigation) = decision.downcast_ref::<webkit::NavigationPolicyDecision>()
            else {
                decision.ignore();
                status.set_text("Blocked an unrecognized navigation request.");
                return true;
            };
            let Some(mut action) = navigation.navigation_action() else {
                decision.ignore();
                status.set_text("Blocked navigation without a valid request.");
                return true;
            };
            let Some(uri) = action
                .request()
                .and_then(|request| request.uri().map(|uri| uri.to_string()))
            else {
                decision.ignore();
                status.set_text("Blocked navigation without a destination URL.");
                return true;
            };
            if !is_supported_navigation_uri(&uri) {
                decision.ignore();
                status.set_text("Blocked navigation to an unsupported URL scheme.");
                return true;
            }
            let active_source = sources.borrow().get(current.get()).cloned();
            if !is_allowed_navigation_uri(&uri, active_source.as_deref()) {
                decision.ignore();
                status.set_text("Blocked navigation from a website to another local file.");
                return true;
            }
            if open_in_browser.get()
                && action.navigation_type() == webkit::NavigationType::LinkClicked
                && is_http_url(&uri)
            {
                if let Err(error) = gtk::gio::AppInfo::launch_default_for_uri(
                    &uri,
                    None::<&gtk::gio::AppLaunchContext>,
                ) {
                    eprintln!("Could not open external link {uri}: {error}");
                    status.set_text(&format!(
                        "Could not open link in the default browser: {error}"
                    ));
                }
                decision.ignore();
                return true;
            }
            false
        }
    });

    let controls = gtk::Box::new(gtk::Orientation::Vertical, 8);
    controls.set_margin_top(12);
    controls.set_margin_bottom(12);
    controls.set_margin_start(12);
    controls.set_margin_end(12);
    let header = gtk::Label::new(Some("Websites"));
    header.add_css_class("title-3");
    header.set_xalign(0.0);
    controls.append(&header);
    if !allow_self_signed_hosts.is_empty() {
        let trusted_hosts = allow_self_signed_hosts.join(", ");
        let tls_notice = gtk::Label::new(Some(&format!(
            "TLS certificate exception enabled for {trusted_hosts}. Only unknown-CA errors are accepted. Use this only for hosts you trust."
        )));
        tls_notice.set_wrap(true);
        tls_notice.set_xalign(0.0);
        tls_notice.add_css_class("warning");
        controls.append(&tls_notice);
    }
    controls.append(&status);

    let navigation = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    navigation.set_homogeneous(true);
    let previous_button = gtk::Button::with_label("Previous");
    let next_button = gtk::Button::with_label("Next");
    let random_button = gtk::Button::with_label("Random");
    let reload_button = gtk::Button::with_label("Reload");
    navigation.append(&previous_button);
    navigation.append(&next_button);
    navigation.append(&random_button);
    navigation.append(&reload_button);

    let history = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    history.set_homogeneous(true);
    let back_button = gtk::Button::with_label("Back");
    let forward_button = gtk::Button::with_label("Forward");
    back_button.set_sensitive(false);
    forward_button.set_sensitive(false);
    history.append(&back_button);
    history.append(&forward_button);

    let websites_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    websites_page.set_margin_top(10);
    websites_page.append(&navigation);
    websites_page.append(&history);
    let source_heading = gtk::Label::new(Some("Websites"));
    source_heading.add_css_class("title-4");
    source_heading.set_xalign(0.0);
    websites_page.append(&source_heading);
    let source_list = gtk::ListBox::new();
    source_list.set_selection_mode(gtk::SelectionMode::Single);
    let source_list_scroll = gtk::ScrolledWindow::new();
    source_list_scroll.set_min_content_height(110);
    source_list_scroll.set_max_content_height(180);
    source_list_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    source_list_scroll.set_child(Some(&source_list));
    populate_source_list(
        &source_list,
        &sources.borrow(),
        &source_settings.borrow(),
        initial_index,
    );
    websites_page.append(&source_list_scroll);

    let initial_page_settings = source_settings.borrow()[&sources.borrow()[initial_index]].clone();
    let page_settings = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let zoom_entry = gtk::Entry::new();
    zoom_entry.set_placeholder_text(Some("Zoom (0.25–5.0)"));
    zoom_entry.set_text(
        &source_settings.borrow()[&sources.borrow()[initial_index]]
            .zoom
            .to_string(),
    );
    let opacity_entry = gtk::Entry::new();
    opacity_entry.set_placeholder_text(Some("Opacity (0.0–1.0)"));
    opacity_entry.set_text(
        &source_settings.borrow()[&sources.borrow()[initial_index]]
            .opacity
            .to_string(),
    );
    let reload_entry = gtk::Entry::new();
    reload_entry.set_placeholder_text(Some("Reload seconds (0 disables)"));
    reload_entry.set_text(
        &source_settings.borrow()[&sources.borrow()[initial_index]]
            .reload_seconds
            .to_string(),
    );
    let save_settings_button = gtk::Button::with_label("Save page settings");
    let invert_check = gtk::CheckButton::with_label("Invert website colors");
    invert_check.set_active(initial_page_settings.invert_colors);
    let mute_check = gtk::CheckButton::with_label("Mute website audio");
    mute_check.set_active(initial_page_settings.mute_audio);
    let transparent_check = gtk::CheckButton::with_label("Transparent website background");
    transparent_check.set_active(initial_page_settings.transparent_background);
    page_settings.append(&zoom_entry);
    page_settings.append(&opacity_entry);
    page_settings.append(&reload_entry);
    let settings_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    settings_page.set_margin_top(10);
    let display_heading = gtk::Label::new(Some("This website"));
    display_heading.add_css_class("heading");
    display_heading.set_xalign(0.0);
    settings_page.append(&display_heading);
    settings_page.append(&page_settings);
    settings_page.append(&invert_check);
    settings_page.append(&mute_check);
    settings_page.append(&transparent_check);
    settings_page.append(&save_settings_button);

    let power_heading = gtk::Label::new(Some("Power"));
    power_heading.add_css_class("heading");
    power_heading.set_xalign(0.0);
    settings_page.append(&power_heading);
    let battery_check = gtk::CheckButton::with_label("Deactivate wallpaper on battery power");
    battery_check.set_active(deactivate_on_battery);
    settings_page.append(&battery_check);
    {
        let enabled = battery_deactivation_enabled.clone();
        let settings_path = power_settings_path.clone();
        let wallpaper = window.clone();
        let paused = wallpaper_paused.clone();
        let status = status.clone();
        battery_check.connect_toggled(move |check| {
            let value = check.is_active();
            enabled.set(value);
            if let Err(error) = save_boolean_setting(&settings_path, value) {
                status.set_text(&format!(
                    "Changed battery behavior, but could not save it: {error:#}"
                ));
            } else {
                status.set_text(if value {
                    "Wallpaper will pause while the battery is discharging."
                } else {
                    "Battery-aware wallpaper deactivation is off."
                });
            }
            wallpaper.set_visible(!paused.get() && (!value || !is_on_battery()));
        });
    }

    let external_links_check =
        gtk::CheckButton::with_label("Open external links in default browser");
    external_links_check.set_active(open_external_links);
    settings_page.append(&external_links_check);
    {
        let enabled = external_links_in_browser.clone();
        let settings_path = integration_settings_path.clone();
        let status = status.clone();
        external_links_check.connect_toggled(move |check| {
            let value = check.is_active();
            enabled.set(value);
            if let Err(error) = save_boolean_setting(&settings_path, value) {
                status.set_text(&format!(
                    "Changed external link behavior, but could not save it: {error:#}"
                ));
            } else {
                status.set_text(if value {
                    "Links opened from the wallpaper will use the default browser."
                } else {
                    "Links will stay in the wallpaper web view."
                });
            }
        });
    }

    let css_editor = gtk::TextView::new();
    css_editor.set_monospace(true);
    css_editor.set_wrap_mode(gtk::WrapMode::None);
    let css_buffer = css_editor.buffer();
    css_buffer.set_text(initial_page_settings.custom_css.as_deref().unwrap_or(""));
    let css_scroll = gtk::ScrolledWindow::new();
    css_scroll.set_min_content_height(100);
    css_scroll.set_child(Some(&css_editor));
    let css_expander = gtk::Expander::new(Some("Custom CSS for this page"));
    css_expander.set_child(Some(&css_scroll));
    settings_page.append(&css_expander);

    let js_editor = gtk::TextView::new();
    js_editor.set_monospace(true);
    js_editor.set_wrap_mode(gtk::WrapMode::None);
    let js_buffer = js_editor.buffer();
    js_buffer.set_text(initial_page_settings.custom_js.as_deref().unwrap_or(""));
    let js_scroll = gtk::ScrolledWindow::new();
    js_scroll.set_min_content_height(100);
    js_scroll.set_child(Some(&js_editor));
    let js_expander = gtk::Expander::new(Some("Custom JavaScript for this page"));
    js_expander.set_child(Some(&js_scroll));
    settings_page.append(&js_expander);

    let user_agent_entry = gtk::Entry::new();
    user_agent_entry.set_placeholder_text(Some("User-Agent (blank uses WebKit default)"));
    user_agent_entry.set_text(initial_page_settings.user_agent.as_deref().unwrap_or(""));
    settings_page.append(&user_agent_entry);

    let monitor_entry = gtk::Entry::new();
    monitor_entry.set_placeholder_text(Some("Display connector (blank uses launch monitor)"));
    monitor_entry.set_text(
        initial_page_settings
            .monitor_connector
            .as_deref()
            .unwrap_or(""),
    );
    settings_page.append(&monitor_entry);

    let source_entry = gtk::Entry::new();
    source_entry.set_placeholder_text(Some("https://example.com"));
    source_entry.set_hexpand(true);
    websites_page.append(&source_entry);
    let source_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    source_actions.set_homogeneous(true);
    let add_button = gtk::Button::with_label("Add source");
    let remove_button = gtk::Button::with_label("Remove active");
    let move_up_button = gtk::Button::with_label("Move up");
    let move_down_button = gtk::Button::with_label("Move down");
    source_actions.append(&add_button);
    source_actions.append(&remove_button);
    websites_page.append(&source_actions);
    let order_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    order_actions.set_homogeneous(true);
    order_actions.append(&move_up_button);
    order_actions.append(&move_down_button);
    websites_page.append(&order_actions);

    let browse_button = gtk::Button::with_label("Enable browsing mode");
    websites_page.append(&browse_button);
    let pause_button = gtk::Button::with_label("Pause wallpaper");
    websites_page.append(&pause_button);
    {
        let paused = wallpaper_paused.clone();
        let battery_enabled = battery_deactivation_enabled.clone();
        let wallpaper = window.clone();
        let status = status.clone();
        pause_button.connect_clicked(move |button| {
            let value = !paused.get();
            paused.set(value);
            wallpaper.set_visible(!value && (!battery_enabled.get() || !is_on_battery()));
            button.set_label(if value {
                "Resume wallpaper"
            } else {
                "Pause wallpaper"
            });
            status.set_text(if value {
                "Wallpaper paused. The controller remains available."
            } else {
                "Wallpaper resumed."
            });
        });
    }
    let pages = gtk::Notebook::new();
    pages.append_page(&websites_page, Some(&gtk::Label::new(Some("Websites"))));
    let settings_scroll = gtk::ScrolledWindow::new();
    settings_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    settings_scroll.set_child(Some(&settings_page));
    pages.append_page(&settings_scroll, Some(&gtk::Label::new(Some("Settings"))));
    controls.append(&pages);
    let quit_button = gtk::Button::with_label("Quit wallpaper");
    quit_button.set_tooltip_text(Some("Quit the wallpaper process."));
    quit_button.add_css_class("destructive-action");
    quit_button.set_halign(gtk::Align::End);

    let controls_window = ApplicationWindow::builder()
        .application(app)
        .title("Linux Live Wallpaper")
        .default_width(380)
        .default_height(480)
        .child(&gtk::Box::new(gtk::Orientation::Vertical, 6))
        .build();
    controls_window.set_tooltip_text(Some(
        "Close this window to hide the controller. The wallpaper keeps running; use Quit wallpaper to exit.",
    ));
    if let Some(root) = controls_window.child().and_downcast::<gtk::Box>() {
        root.append(&controls);
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        footer.set_margin_start(12);
        footer.set_margin_end(12);
        footer.set_margin_bottom(10);
        footer.set_halign(gtk::Align::End);
        footer.append(&quit_button);
        root.append(&footer);
    }
    let tray_connection =
        match register_status_notifier_item(&controls_window, &tray_icon_visible, app) {
            Ok(connection) => Some(connection),
            Err(error) => {
                eprintln!("Could not register the desktop tray icon: {error:#}");
                None
            }
        };
    let tray_icon_check = gtk::CheckButton::with_label("Show icon in desktop panel");
    tray_icon_check.set_active(show_tray_icon);
    settings_page.append(&tray_icon_check);
    {
        let visible = tray_icon_visible.clone();
        let connection = tray_connection.clone();
        let settings_path = tray_settings_path.clone();
        let status = status.clone();
        tray_icon_check.connect_toggled(move |check| {
            let value = check.is_active();
            visible.set(value);
            let save_result = save_boolean_setting(&settings_path, value);
            let update_result = connection
                .as_ref()
                .context("KDE tray connection is unavailable")
                .and_then(|connection| set_tray_icon_visible(connection, value));
            match (save_result, update_result) {
                (Ok(()), Ok(())) => status.set_text(if value {
                    "The panel icon is visible. Click it to open the controller."
                } else {
                    "The panel icon is hidden. Open the controller from the app launcher."
                }),
                (Err(error), _) => status.set_text(&format!(
                    "Changed panel icon visibility, but could not save it: {error:#}"
                )),
                (_, Err(error)) => status.set_text(&format!(
                    "Changed the saved panel icon setting, but could not update KDE: {error:#}"
                )),
            }
        });
    }
    let shortcuts_heading = gtk::Label::new(Some("Keyboard shortcuts"));
    shortcuts_heading.add_css_class("heading");
    shortcuts_heading.set_xalign(0.0);
    settings_page.append(&shortcuts_heading);
    let configure_shortcuts_button = gtk::Button::with_label("Configure global shortcuts…");
    configure_shortcuts_button.set_halign(gtk::Align::Start);
    settings_page.append(&configure_shortcuts_button);
    {
        let app = app.clone();
        let status = status.clone();
        configure_shortcuts_button.connect_clicked(move |_| {
            let result = gtk::gio::bus_get_sync(
                gtk::gio::BusType::Session,
                None::<&gtk::gio::Cancellable>,
            )
            .context("could not connect to the desktop session bus")
            .and_then(|connection| configure_global_shortcuts(&app, &connection));
            match result {
                Ok(()) => status.set_text("Global shortcuts are configured. You can change them in the desktop shortcut dialog."),
                Err(error) => status.set_text(&format!("Could not configure global shortcuts: {error:#}")),
            }
        });
    }
    {
        let action = gtk::gio::SimpleAction::new("configure-global-shortcuts", None);
        let button = configure_shortcuts_button.clone();
        action.connect_activate(move |_, _| button.emit_clicked());
        app.add_action(&action);
    }

    {
        let view = webview.clone();
        let sources = sources.clone();
        let current = current.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        previous_button.connect_clicked(move |_| {
            let list = sources.borrow();
            let index = (current.get() + list.len() - 1) % list.len();
            drop(list);
            current.set(index);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }
    {
        let view = webview.clone();
        let sources = sources.clone();
        let current = current.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        next_button.connect_clicked(move |_| {
            let list = sources.borrow();
            let index = (current.get() + 1) % list.len();
            drop(list);
            current.set(index);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }
    {
        let view = webview.clone();
        let sources = sources.clone();
        let current = current.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        random_button.connect_clicked(move |_| {
            let list = sources.borrow();
            if list.len() < 2 {
                return;
            }
            let next = random_source_index(current.get(), list.len());
            drop(list);
            current.set(next);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }
    {
        let settings = source_settings.clone();
        let settings_path = settings_path.clone();
        let sources = sources.clone();
        let current = current.clone();
        let view = webview.clone();
        let status = status.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        let active_source_path = active_source_path.clone();
        let invert_check = invert_check.clone();
        let mute_check = mute_check.clone();
        let transparent_check = transparent_check.clone();
        save_settings_button.connect_clicked(move |_| {
            let parsed_zoom = match parse_zoom(zoom_entry.text().trim()) {
                Ok(value) => value,
                Err(error) => {
                    status.set_text(&format!("{error:#}"));
                    return;
                }
            };
            let parsed_opacity = match parse_opacity(opacity_entry.text().trim()) {
                Ok(value) => value,
                Err(error) => {
                    status.set_text(&format!("{error:#}"));
                    return;
                }
            };
            let parsed_reload = match reload_entry.text().trim().parse::<u32>() {
                Ok(value) => value,
                Err(_) => {
                    status.set_text("Reload interval must be a whole number of seconds.");
                    return;
                }
            };
            let list = sources.borrow();
            let address = list[current.get().min(list.len() - 1)].clone();
            drop(list);
            let css_start = css_buffer.start_iter();
            let css_end = css_buffer.end_iter();
            let css_text = css_buffer.text(&css_start, &css_end, true).to_string();
            let js_start = js_buffer.start_iter();
            let js_end = js_buffer.end_iter();
            let js_text = js_buffer.text(&js_start, &js_end, true).to_string();
            let user_agent_text = user_agent_entry.text().to_string();
            let user_agent = if user_agent_text.trim().is_empty() {
                None
            } else {
                Some(user_agent_text)
            };
            let monitor_text = monitor_entry.text().trim().to_owned();
            let monitor_connector = if monitor_text.is_empty() {
                None
            } else if find_monitor_by_connector(&display, &monitor_text).is_some() {
                Some(monitor_text)
            } else {
                status.set_text("That display connector is not currently connected.");
                return;
            };
            {
                let mut all_settings = settings.borrow_mut();
                let Some(page) = all_settings.get_mut(&address) else {
                    status.set_text("Could not find settings for the active page.");
                    return;
                };
                page.zoom = parsed_zoom;
                page.opacity = parsed_opacity;
                page.reload_seconds = parsed_reload;
                page.custom_css = Some(css_text);
                page.custom_js = Some(js_text);
                page.user_agent = user_agent;
                page.monitor_connector = monitor_connector;
                page.invert_colors = invert_check.is_active();
                page.mute_audio = mute_check.is_active();
                page.transparent_background = transparent_check.is_active();
            }
            if let Err(error) = save_source_settings(&settings_path, &settings.borrow()) {
                status.set_text(&format!("Could not save page settings: {error}"));
                return;
            }
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
            status.set_text("Saved settings for this page.");
        });
    }

    {
        let view = webview.clone();
        reload_button.connect_clicked(move |_| view.reload());
    }
    {
        let view = webview.clone();
        back_button.connect_clicked(move |_| {
            if view.can_go_back() {
                view.go_back();
            }
        });
    }
    {
        let view = webview.clone();
        forward_button.connect_clicked(move |_| {
            if view.can_go_forward() {
                view.go_forward();
            }
        });
    }
    {
        let browsing = browsing.clone();
        let settings = source_settings.clone();
        let settings_path = settings_path.clone();
        let sources = sources.clone();
        let current = current.clone();
        let zoom_entry = zoom_entry.clone();
        let status = status.clone();
        webview.connect_context_menu(move |view, menu, _| {
            if !browsing.get() {
                return false;
            }

            let back = gtk::gio::SimpleAction::new("wallpaper-back", None);
            back.set_enabled(view.can_go_back());
            let back_view = view.clone();
            back.connect_activate(move |_, _| back_view.go_back());
            menu.append(&webkit::ContextMenuItem::from_gaction(&back, "Back", None));

            let forward = gtk::gio::SimpleAction::new("wallpaper-forward", None);
            forward.set_enabled(view.can_go_forward());
            let forward_view = view.clone();
            forward.connect_activate(move |_, _| forward_view.go_forward());
            menu.append(&webkit::ContextMenuItem::from_gaction(
                &forward, "Forward", None,
            ));

            let reload = gtk::gio::SimpleAction::new("wallpaper-reload", None);
            let reload_view = view.clone();
            reload.connect_activate(move |_, _| reload_view.reload());
            menu.append(&webkit::ContextMenuItem::from_gaction(
                &reload, "Reload", None,
            ));

            let zoom_in = gtk::gio::SimpleAction::new("wallpaper-zoom-in", None);
            let zoom_view = view.clone();
            let zoom_settings = settings.clone();
            let zoom_path = settings_path.clone();
            let zoom_sources = sources.clone();
            let zoom_current = current.clone();
            let zoom_in_entry = zoom_entry.clone();
            let zoom_status = status.clone();
            zoom_in.connect_activate(move |_, _| {
                adjust_zoom(
                    &zoom_view,
                    1.1,
                    &zoom_settings,
                    &zoom_path,
                    &zoom_sources,
                    &zoom_current,
                    &zoom_in_entry,
                    &zoom_status,
                );
            });
            menu.append(&webkit::ContextMenuItem::from_gaction(
                &zoom_in, "Zoom In", None,
            ));

            let zoom_out = gtk::gio::SimpleAction::new("wallpaper-zoom-out", None);
            let zoom_view = view.clone();
            let zoom_settings = settings.clone();
            let zoom_path = settings_path.clone();
            let zoom_sources = sources.clone();
            let zoom_current = current.clone();
            let zoom_out_entry = zoom_entry.clone();
            let zoom_status = status.clone();
            zoom_out.connect_activate(move |_, _| {
                adjust_zoom(
                    &zoom_view,
                    1.0 / 1.1,
                    &zoom_settings,
                    &zoom_path,
                    &zoom_sources,
                    &zoom_current,
                    &zoom_out_entry,
                    &zoom_status,
                );
            });
            menu.append(&webkit::ContextMenuItem::from_gaction(
                &zoom_out, "Zoom Out", None,
            ));

            let inspect = gtk::gio::SimpleAction::new("wallpaper-inspect-page", None);
            let inspected_view = view.clone();
            inspect.connect_activate(move |_, _| {
                if let Some(inspector) = inspected_view.inspector() {
                    inspector.show();
                }
            });
            menu.append(&webkit::ContextMenuItem::from_gaction(
                &inspect,
                "Inspect Page",
                None,
            ));
            false
        });
    }
    {
        let back_button = back_button.clone();
        let forward_button = forward_button.clone();
        let status = status.clone();
        let browsing = browsing.clone();
        webview.connect_load_changed(move |view, event| {
            back_button.set_sensitive(view.can_go_back());
            forward_button.set_sensitive(view.can_go_forward());
            match event {
                webkit::LoadEvent::Started => {
                    let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
                    status.set_text(&format!("Loading {uri}"));
                }
                webkit::LoadEvent::Committed => {
                    let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
                    status.set_text(&format!("Loaded response from {uri}"));
                }
                webkit::LoadEvent::Finished => {
                    set_browsing_mode_class(view, browsing.get());
                    let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
                    status.set_text(&uri);
                }
                _ => {}
            }
        });
    }
    {
        let status = status.clone();
        webview.connect_load_failed(move |_, _event, failing_uri, error| {
            let message = format!("Could not load {failing_uri}: {error}");
            eprintln!("{message}");
            status.set_text(&message);
            false
        });
    }
    let initial_url = resolve_url(&urls[initial_index], screen_dimensions.get());
    webview.load_uri(&initial_url);

    {
        let path = config_path.clone();
        let sources = sources.clone();
        let current = current.clone();
        let entry = source_entry.clone();
        let view = webview.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let settings_path = settings_path.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let default_page_settings = default_page_settings.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        let source_list = source_list.clone();
        let pending_title = pending_source_title.clone();
        add_button.connect_clicked(move |_| {
            let address = entry.text().trim().to_owned();
            if !is_supported_url(&address) {
                pending_title.borrow_mut().take();
                status.set_text("Enter a valid http://, https:// or file:// URL.");
                return;
            }
            let mut updated = sources.borrow().clone();
            let title = pending_title
                .borrow_mut()
                .take()
                .filter(|title| !title.is_empty());
            if updated.contains(&address) {
                if let Some(title) = title {
                    let mut updated_settings = settings.borrow().clone();
                    if let Some(setting) = updated_settings.get_mut(&address) {
                        setting.title = Some(title);
                        if let Err(error) = save_source_settings(&settings_path, &updated_settings)
                        {
                            status.set_text(&format!("Could not save website title: {error}"));
                            return;
                        }
                        *settings.borrow_mut() = updated_settings;
                        populate_source_list(
                            &source_list,
                            &sources.borrow(),
                            &settings.borrow(),
                            current.get(),
                        );
                        status.set_text("Updated website title.");
                        return;
                    }
                }
                status.set_text("That source is already in the list.");
                return;
            }
            updated.push(address.clone());
            let mut updated_settings = settings.borrow().clone();
            let mut new_setting = default_page_settings.clone();
            new_setting.title = title;
            updated_settings.insert(address.clone(), new_setting);
            if let Err(error) = save_source_settings(&settings_path, &updated_settings) {
                status.set_text(&format!("Could not save page settings: {error}"));
                return;
            }
            if let Err(error) = save_sources(&path, &updated) {
                let _ = save_source_settings(&settings_path, &settings.borrow());
                status.set_text(&format!("Could not save sources: {error}"));
                return;
            }
            *settings.borrow_mut() = updated_settings;
            *sources.borrow_mut() = updated;
            populate_source_list(
                &source_list,
                &sources.borrow(),
                &settings.borrow(),
                usize::MAX,
            );
            current.set(sources.borrow().len() - 1);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
            entry.set_text("");
        });
    }
    {
        let path = config_path.clone();
        let sources = sources.clone();
        let current = current.clone();
        let view = webview.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let settings_path = settings_path.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        let source_list = source_list.clone();
        remove_button.connect_clicked(move |_| {
            let mut updated = sources.borrow().clone();
            if updated.len() <= 1 {
                status.set_text("Keep at least one source in the list.");
                return;
            }
            let removed_url = updated.remove(current.get().min(updated.len() - 1));
            let mut updated_settings = settings.borrow().clone();
            updated_settings.remove(&removed_url);
            if let Err(error) = save_source_settings(&settings_path, &updated_settings) {
                status.set_text(&format!("Could not save page settings: {error}"));
                return;
            }
            if let Err(error) = save_sources(&path, &updated) {
                status.set_text(&format!("Could not save sources: {error}"));
                return;
            }
            *settings.borrow_mut() = updated_settings;
            *sources.borrow_mut() = updated;
            populate_source_list(
                &source_list,
                &sources.borrow(),
                &settings.borrow(),
                usize::MAX,
            );
            current.set(current.get().min(sources.borrow().len() - 1));
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }
    for (button, direction) in [(&move_up_button, -1isize), (&move_down_button, 1isize)] {
        let path = config_path.clone();
        let sources = sources.clone();
        let current = current.clone();
        let view = webview.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        let source_list = source_list.clone();
        button.connect_clicked(move |_| {
            let mut updated = sources.borrow().clone();
            let index = current.get();
            let target = index as isize + direction;
            if target < 0 || target >= updated.len() as isize {
                return;
            }
            updated.swap(index, target as usize);
            if let Err(error) = save_sources(&path, &updated) {
                status.set_text(&format!("Could not save sources: {error}"));
                return;
            }
            *sources.borrow_mut() = updated;
            populate_source_list(
                &source_list,
                &sources.borrow(),
                &settings.borrow(),
                usize::MAX,
            );
            current.set(target as usize);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }

    {
        let monitors = display.monitors();
        let sources = sources.clone();
        let current = current.clone();
        let settings = source_settings.clone();
        let selected_monitor = selected_monitor.clone();
        let display = display.clone();
        let window = window.clone();
        let controls_window = controls_window.clone();
        let status = status.clone();
        let view = webview.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let zoom_entry = zoom_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let reload_entry = reload_entry.clone();
        let launch_monitor = launch_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        let active_source_path = active_source_path.clone();
        let battery_deactivation_enabled = battery_deactivation_enabled.clone();
        let wallpaper_paused = wallpaper_paused.clone();
        monitors.connect_items_changed(move |_, _, _, _| {
            if monitor_at(&display, 0).is_none() {
                *selected_monitor.borrow_mut() = None;
                window.set_visible(false);
                controls_window.set_visible(false);
                status.set_text("No displays connected; waiting for a display.");
                return;
            }
            let visible = !wallpaper_paused.get()
                && (!battery_deactivation_enabled.get() || !is_on_battery());
            window.set_visible(visible);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }

    set_wallpaper_interactive(&window, initial_browsing_mode);
    browse_button.set_label(if initial_browsing_mode {
        "Disable browsing mode"
    } else {
        "Enable browsing mode"
    });
    {
        let wallpaper = window.clone();
        let view = webview.clone();
        let browsing = browsing.clone();
        let browsing_mode_path = browsing_mode_path.clone();
        let status = status.clone();
        browse_button.connect_clicked(move |button| {
            let enabled = !browsing.get();
            browsing.set(enabled);
            set_browsing_mode_class(&view, enabled);
            if let Some(path) = browsing_mode_path.as_ref().as_deref() {
                if let Err(error) = save_browsing_mode(path, enabled) {
                    status.set_text(&format!(
                        "Changed browsing mode, but could not save it: {error:#}"
                    ));
                }
            }
            set_wallpaper_interactive(&wallpaper, enabled);
            button.set_label(if enabled {
                "Disable browsing mode"
            } else {
                "Enable browsing mode"
            });
        });
    }
    {
        let gesture = gtk::GestureZoom::new();
        let base_zoom = Rc::new(Cell::new(webview.property::<f64>("zoom-level")));
        let previous_zoom = Rc::new(Cell::new(webview.property::<f64>("zoom-level")));
        let focal_point = Rc::new(Cell::new((0.0f64, 0.0f64)));

        {
            let view = webview.clone();
            let base_zoom = base_zoom.clone();
            let previous_zoom = previous_zoom.clone();
            let focal_point = focal_point.clone();
            gesture.connect_begin(move |gesture, _| {
                let zoom = view.property::<f64>("zoom-level");
                base_zoom.set(zoom);
                previous_zoom.set(zoom);
                if let Some(point) = gesture.bounding_box_center() {
                    focal_point.set(point);
                }
            });
        }
        {
            let view = webview.clone();
            let browsing = browsing.clone();
            let base_zoom = base_zoom.clone();
            let previous_zoom = previous_zoom.clone();
            let focal_point = focal_point.clone();
            let zoom_entry = zoom_entry.clone();
            gesture.connect_scale_changed(move |_, scale| {
                if !browsing.get() || !scale.is_finite() || scale <= 0.0 {
                    return;
                }
                let zoom = (base_zoom.get() * scale).clamp(0.25, 5.0);
                let prior = previous_zoom.get();
                if (zoom - prior).abs() < f64::EPSILON {
                    return;
                }
                let (x, y) = focal_point.get();
                view.set_zoom_level(zoom);
                let preserve_focal_content = format!(
                    "(()=>{{const x={x};const y={y};const oldZoom={prior};const newZoom={zoom};const pageX=window.scrollX+x/oldZoom;const pageY=window.scrollY+y/oldZoom;window.scrollTo(pageX-x/newZoom,pageY-y/newZoom);}})();"
                );
                view.evaluate_javascript(
                    &preserve_focal_content,
                    None,
                    None,
                    None::<&gtk::gio::Cancellable>,
                    |_| {},
                );
                previous_zoom.set(zoom);
                zoom_entry.set_text(&zoom.to_string());
            });
        }
        {
            let view = webview.clone();
            let settings = source_settings.clone();
            let settings_path = settings_path.clone();
            let sources = sources.clone();
            let current = current.clone();
            let zoom_entry = zoom_entry.clone();
            let status = status.clone();
            let browsing = browsing.clone();
            gesture.connect_end(move |_, _| {
                if !browsing.get() {
                    return;
                }
                let zoom = view.property::<f64>("zoom-level");
                persist_zoom_level(
                    &view,
                    zoom,
                    &settings,
                    &settings_path,
                    &sources,
                    &current,
                    &zoom_entry,
                    &status,
                );
            });
        }
        webview.add_controller(gesture);
    }
    {
        let app = app.clone();
        quit_button.connect_clicked(move |_| app.quit());
    }
    {
        let controller = controls_window.clone();
        controls_window.connect_close_request(move |_| {
            controller.set_visible(false);
            gtk::glib::Propagation::Stop
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    {
        let view = webview.clone();
        let sources = sources.clone();
        let current = current.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let wallpaper = window.clone();
        let browsing = browsing.clone();
        let browse_button = browse_button.clone();
        let pause_button = pause_button.clone();
        let random_button = random_button.clone();
        let browsing_mode_path = browsing_mode_path.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        key_controller.connect_key_pressed(move |_, key, _, modifiers| {
            use gtk::gdk::{Key, ModifierType};

            if modifiers.contains(ModifierType::CONTROL_MASK) && key == Key::r {
                view.reload();
                gtk::glib::Propagation::Stop
            } else if modifiers.contains(ModifierType::ALT_MASK) && key == Key::Left {
                let list = sources.borrow();
                let index = (current.get() + list.len() - 1) % list.len();
                drop(list);
                current.set(index);
                load_current(
                    &view,
                    &sources,
                    &current,
                    &status,
                    &settings,
                    &content_manager,
                    &base_css,
                    &web_settings,
                    &css_buffer,
                    &js_buffer,
                    &user_agent_entry,
                    &monitor_entry,
                    &zoom_entry,
                    &opacity_entry,
                    &reload_entry,
                    &display,
                    &window,
                    &launch_monitor,
                    &selected_monitor,
                    &screen_dimensions,
                    active_source_path.as_ref().as_deref(),
                );
                gtk::glib::Propagation::Stop
            } else if modifiers.contains(ModifierType::ALT_MASK) && key == Key::Right {
                let list = sources.borrow();
                let index = (current.get() + 1) % list.len();
                drop(list);
                current.set(index);
                load_current(
                    &view,
                    &sources,
                    &current,
                    &status,
                    &settings,
                    &content_manager,
                    &base_css,
                    &web_settings,
                    &css_buffer,
                    &js_buffer,
                    &user_agent_entry,
                    &monitor_entry,
                    &zoom_entry,
                    &opacity_entry,
                    &reload_entry,
                    &display,
                    &window,
                    &launch_monitor,
                    &selected_monitor,
                    &screen_dimensions,
                    active_source_path.as_ref().as_deref(),
                );
                gtk::glib::Propagation::Stop
            } else if modifiers.contains(ModifierType::ALT_MASK) && key == Key::r {
                random_button.emit_clicked();
                gtk::glib::Propagation::Stop
            } else if modifiers.contains(ModifierType::CONTROL_MASK) && key == Key::p {
                pause_button.emit_clicked();
                gtk::glib::Propagation::Stop
            } else if modifiers.contains(ModifierType::CONTROL_MASK) && key == Key::b {
                let enabled = !browsing.get();
                browsing.set(enabled);
                set_browsing_mode_class(&view, enabled);
                if let Some(path) = browsing_mode_path.as_ref().as_deref() {
                    if let Err(error) = save_browsing_mode(path, enabled) {
                        status.set_text(&format!(
                            "Changed browsing mode, but could not save it: {error:#}"
                        ));
                    }
                }
                set_wallpaper_interactive(&wallpaper, enabled);
                browse_button.set_label(if enabled {
                    "Disable browsing mode"
                } else {
                    "Enable browsing mode"
                });
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
    }
    controls_window.add_controller(key_controller);

    for (name, button) in [
        ("previous", &previous_button),
        ("next", &next_button),
        ("random", &random_button),
        ("reload", &reload_button),
        ("toggle-browsing-mode", &browse_button),
        ("toggle-pause", &pause_button),
    ] {
        let action = gtk::gio::SimpleAction::new(name, None);
        let button = button.clone();
        action.connect_activate(move |_, _| button.emit_clicked());
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new("show-controller", None);
        let controller = controls_window.clone();
        action.connect_activate(move |_, _| controller.present());
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new("quit", None);
        let application = app.clone();
        action.connect_activate(move |_, _| application.quit());
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new("toggle-controller", None);
        let controller = controls_window.clone();
        action.connect_activate(move |_, _| {
            if controller.is_visible() {
                controller.set_visible(false);
            } else {
                controller.present();
            }
        });
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new("toggle-tray-icon", None);
        let setting = tray_icon_check.clone();
        action.connect_activate(move |_, _| setting.set_active(!setting.is_active()));
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new(
            "add-website",
            Some(
                gtk::glib::VariantTy::new("(ss)")
                    .expect("valid URL and title action parameter type"),
            ),
        );
        let entry = source_entry.clone();
        let add = add_button.clone();
        let title = pending_source_title.clone();
        action.connect_activate(move |_, parameter| {
            if let Some((url, website_title)) =
                parameter.and_then(|value| value.get::<(String, String)>())
            {
                entry.set_text(&url);
                *title.borrow_mut() = Some(website_title);
                add.emit_clicked();
            }
        });
        app.add_action(&action);
    }
    {
        let action = gtk::gio::SimpleAction::new(
            "set-current-website",
            Some(gtk::glib::VariantTy::new("(s)").expect("valid URL action parameter type")),
        );
        let sources = sources.clone();
        let source_list = source_list.clone();
        action.connect_activate(move |_, parameter| {
            let Some((url,)) = parameter.and_then(|value| value.get::<(String,)>()) else {
                return;
            };
            if let Some(index) = sources.borrow().iter().position(|source| source == &url) {
                if let Some(row) = source_list.row_at_index(index as i32) {
                    source_list.select_row(Some(&row));
                }
            }
        });
        app.add_action(&action);
    }
    {
        let view = webview.clone();
        let sources = sources.clone();
        let current = current.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        source_list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let index = row.index() as usize;
            if index >= sources.borrow().len() || current.get() == index {
                return;
            }
            current.set(index);
            load_current(
                &view,
                &sources,
                &current,
                &status,
                &settings,
                &content_manager,
                &base_css,
                &web_settings,
                &css_buffer,
                &js_buffer,
                &user_agent_entry,
                &monitor_entry,
                &zoom_entry,
                &opacity_entry,
                &reload_entry,
                &display,
                &window,
                &launch_monitor,
                &selected_monitor,
                &screen_dimensions,
                active_source_path.as_ref().as_deref(),
            );
        });
    }

    {
        let source_list = source_list.clone();
        let current = current.clone();
        let sources = sources.clone();
        let settings = source_settings.clone();
        let invert_check = invert_check.clone();
        let mute_check = mute_check.clone();
        let transparent_check = transparent_check.clone();
        let last_invert_source =
            Rc::new(RefCell::new(sources.borrow().get(current.get()).cloned()));
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            let address = sources.borrow().get(current.get()).cloned();
            if address != *last_invert_source.borrow() {
                *last_invert_source.borrow_mut() = address.clone();
                if let Some(setting) = address.and_then(|url| settings.borrow().get(&url).cloned())
                {
                    if invert_check.is_active() != setting.invert_colors {
                        invert_check.set_active(setting.invert_colors);
                    }
                    if mute_check.is_active() != setting.mute_audio {
                        mute_check.set_active(setting.mute_audio);
                    }
                    if transparent_check.is_active() != setting.transparent_background {
                        transparent_check.set_active(setting.transparent_background);
                    }
                }
            }
            if let Some(row) = source_list.row_at_index(current.get() as i32) {
                let selected = source_list.selected_row().map(|selected| selected.index());
                if selected != Some(row.index()) {
                    source_list.select_row(Some(&row));
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    if rotate_seconds > 0 {
        let sources = sources.clone();
        let current = current.clone();
        let view = webview.clone();
        let status = status.clone();
        let settings = source_settings.clone();
        let zoom_entry = zoom_entry.clone();
        let reload_entry = reload_entry.clone();
        let opacity_entry = opacity_entry.clone();
        let active_source_path = active_source_path.clone();
        let content_manager = content_manager.clone();
        let base_css = base_css.clone();
        let web_settings = web_settings.clone();
        let css_buffer = css_buffer.clone();
        let js_buffer = js_buffer.clone();
        let user_agent_entry = user_agent_entry.clone();
        let monitor_entry = monitor_entry.clone();
        let display = display.clone();
        let window = window.clone();
        let launch_monitor = launch_monitor.clone();
        let selected_monitor = selected_monitor.clone();
        let screen_dimensions = screen_dimensions.clone();
        gtk::glib::timeout_add_seconds_local(rotate_seconds, move || {
            let list = sources.borrow();
            if list.len() > 1 {
                let index = (current.get() + 1) % list.len();
                drop(list);
                current.set(index);
                load_current(
                    &view,
                    &sources,
                    &current,
                    &status,
                    &settings,
                    &content_manager,
                    &base_css,
                    &web_settings,
                    &css_buffer,
                    &js_buffer,
                    &user_agent_entry,
                    &monitor_entry,
                    &zoom_entry,
                    &opacity_entry,
                    &reload_entry,
                    &display,
                    &window,
                    &launch_monitor,
                    &selected_monitor,
                    &screen_dimensions,
                    active_source_path.as_ref().as_deref(),
                );
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    {
        let sources = sources.clone();
        let current = current.clone();
        let settings = source_settings.clone();
        let view = webview.clone();
        let wallpaper_window = window.clone();
        let mut elapsed = 0u32;
        let mut last_index = current.get();
        gtk::glib::timeout_add_seconds_local(1, move || {
            let index = current.get();
            if index != last_index {
                last_index = index;
                elapsed = 0;
            }
            let interval = {
                let list = sources.borrow();
                list.get(index)
                    .and_then(|address| {
                        settings
                            .borrow()
                            .get(address)
                            .map(|setting| setting.reload_seconds)
                    })
                    .unwrap_or(0)
            };
            if interval == 0 {
                elapsed = 0;
            } else if wallpaper_window.is_visible() {
                elapsed = elapsed.saturating_add(1);
                if elapsed >= interval {
                    view.reload();
                    elapsed = 0;
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    if !background {
        controls_window.present();
    } else {
        controls_window.set_visible(false);
    }

    let wallpaper_window = window.clone();
    let battery_deactivation_for_timer = battery_deactivation_enabled.clone();
    let paused_for_timer = wallpaper_paused.clone();
    gtk::glib::timeout_add_seconds_local(30, move || {
        wallpaper_window.set_visible(
            !paused_for_timer.get() && (!battery_deactivation_for_timer.get() || !is_on_battery()),
        );
        gtk::glib::ControlFlow::Continue
    });
    if wallpaper_paused.get() || (battery_deactivation_enabled.get() && is_on_battery()) {
        window.set_visible(false);
    }
    Ok(controls_window)
}

fn persist_zoom_level(
    view: &webkit::WebView,
    zoom: f64,
    settings: &RefCell<HashMap<String, SourceSettings>>,
    settings_path: &Path,
    sources: &RefCell<Vec<String>>,
    current: &Cell<usize>,
    zoom_entry: &gtk::Entry,
    status: &gtk::Label,
) {
    let zoom = zoom.clamp(0.25, 5.0);
    view.set_zoom_level(zoom);
    zoom_entry.set_text(&zoom.to_string());

    let address = sources.borrow().get(current.get()).cloned();
    let Some(address) = address else {
        return;
    };
    let result = {
        let mut all_settings = settings.borrow_mut();
        match all_settings.get_mut(&address) {
            Some(page) => {
                page.zoom = zoom;
                save_source_settings(settings_path, &all_settings)
            }
            None => return,
        }
    };
    match result {
        Ok(()) => status.set_text(&format!("Saved page zoom at {:.0}%.", zoom * 100.0)),
        Err(error) => {
            status.set_text(&format!(
                "Changed page zoom, but could not save it: {error:#}"
            ));
        }
    }
}

fn adjust_zoom(
    view: &webkit::WebView,
    factor: f64,
    settings: &RefCell<HashMap<String, SourceSettings>>,
    settings_path: &PathBuf,
    sources: &RefCell<Vec<String>>,
    current: &Cell<usize>,
    zoom_entry: &gtk::Entry,
    status: &gtk::Label,
) {
    let zoom = view.property::<f64>("zoom-level") * factor;
    persist_zoom_level(
        view,
        zoom,
        settings,
        settings_path,
        sources,
        current,
        zoom_entry,
        status,
    );
}

fn load_current(
    view: &webkit::WebView,
    sources: &RefCell<Vec<String>>,
    current: &Cell<usize>,
    status: &gtk::Label,
    settings: &RefCell<HashMap<String, SourceSettings>>,
    content_manager: &webkit::UserContentManager,
    base_css: &str,
    web_settings: &webkit::Settings,
    css_buffer: &gtk::TextBuffer,
    js_buffer: &gtk::TextBuffer,
    user_agent_entry: &gtk::Entry,
    monitor_entry: &gtk::Entry,
    zoom_entry: &gtk::Entry,
    opacity_entry: &gtk::Entry,
    reload_entry: &gtk::Entry,
    display: &gtk::gdk::Display,
    window: &ApplicationWindow,
    launch_monitor: &gtk::gdk::Monitor,
    selected_monitor: &RefCell<Option<gtk::gdk::Monitor>>,
    screen_dimensions: &Cell<(u32, u32)>,
    active_source_path: Option<&Path>,
) {
    let list = sources.borrow();
    if list.is_empty() {
        return;
    }
    let index = current.get().min(list.len() - 1);
    current.set(index);
    let address = list[index].clone();
    drop(list);
    let setting = settings
        .borrow()
        .get(&address)
        .cloned()
        .unwrap_or(SourceSettings {
            title: None,
            invert_colors: false,
            mute_audio: true,
            transparent_background: false,
            zoom: 1.0,
            opacity: 1.0,
            reload_seconds: 0,
            custom_css: None,
            custom_js: None,
            user_agent: None,
            monitor_connector: None,
        });
    let requested_connector = setting.monitor_connector.as_deref();
    let selected = requested_connector
        .and_then(|connector| find_monitor_by_connector(display, connector))
        .or_else(|| {
            launch_monitor
                .connector()
                .as_deref()
                .and_then(|connector| find_monitor_by_connector(display, connector))
        })
        .or_else(|| monitor_at(display, 0));
    let Some(monitor) = selected else {
        status.set_text("No display is available for the wallpaper.");
        return;
    };
    window.set_monitor(&monitor);
    if desktop_backend(&gtk::prelude::WidgetExt::display(window)).ok() == Some(DesktopBackend::X11)
    {
        if let Err(error) = configure_x11_desktop_window(window, &monitor) {
            eprintln!("Could not move the X11 wallpaper to its display: {error:#}");
        }
    }
    *selected_monitor.borrow_mut() = Some(monitor.clone());
    let dimensions = monitor_dimensions(&monitor);
    screen_dimensions.set(dimensions);
    let resolved_address = resolve_url(&address, dimensions);
    apply_source_customizations(content_manager, base_css, &setting, web_settings);
    set_wallpaper_transparency(window, view, setting.transparent_background);
    view.load_uri(&resolved_address);
    view.set_zoom_level(setting.zoom);
    view.set_opacity(setting.opacity);
    view.set_is_muted(setting.mute_audio);
    if requested_connector.is_some() && monitor.connector().as_deref() != requested_connector {
        status.set_text(&format!(
            "{address} (display {requested_connector:?} is disconnected; using {})",
            monitor.connector().as_deref().unwrap_or("current output")
        ));
    } else {
        status.set_text(&address);
    }
    if let Some(path) = active_source_path {
        if let Err(error) = save_active_source(path, &address) {
            status.set_text(&format!(
                "Selected page, but could not save resume state: {error:#}"
            ));
        }
    }
    zoom_entry.set_text(&setting.zoom.to_string());
    opacity_entry.set_text(&setting.opacity.to_string());
    reload_entry.set_text(&setting.reload_seconds.to_string());
    css_buffer.set_text(setting.custom_css.as_deref().unwrap_or(""));
    js_buffer.set_text(setting.custom_js.as_deref().unwrap_or(""));
    user_agent_entry.set_text(setting.user_agent.as_deref().unwrap_or(""));
    monitor_entry.set_text(setting.monitor_connector.as_deref().unwrap_or(""));
}

fn resolve_url(address: &str, dimensions: (u32, u32)) -> String {
    address
        .replace("[[screenWidth]]", &dimensions.0.to_string())
        .replace("[[screenHeight]]", &dimensions.1.to_string())
}

fn set_wallpaper_interactive(window: &ApplicationWindow, enabled: bool) {
    match desktop_backend(&gtk::prelude::WidgetExt::display(window)) {
        Ok(DesktopBackend::Wayland) => {
            if enabled {
                window.set_keyboard_mode(KeyboardMode::OnDemand);
            } else {
                window.set_keyboard_mode(KeyboardMode::None);
            }
        }
        Ok(DesktopBackend::X11) => window.set_focusable(enabled),
        Err(error) => eprintln!("Could not configure wallpaper input mode: {error:#}"),
    }

    if let Some(surface) = window.surface() {
        let region = if enabled {
            gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(
                0,
                0,
                window.width().max(1),
                window.height().max(1),
            ))
        } else {
            gtk::cairo::Region::create()
        };
        surface.set_input_region(&region);
    }
}

fn wallpaper_background(transparent: bool) -> gtk::gdk::RGBA {
    if transparent {
        gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0)
    } else {
        gtk::gdk::RGBA::new(1.0, 1.0, 1.0, 1.0)
    }
}

fn set_wallpaper_transparency(
    window: &ApplicationWindow,
    view: &webkit::WebView,
    transparent: bool,
) {
    if transparent {
        window.add_css_class("linux-live-wallpaper-transparent");
    } else {
        window.remove_css_class("linux-live-wallpaper-transparent");
    }
    view.set_background_color(&wallpaper_background(transparent));
}

fn is_on_battery() -> bool {
    let Ok(supplies) = fs::read_dir("/sys/class/power_supply") else {
        return false;
    };

    supplies.flatten().any(|entry| {
        let path = entry.path();
        let Ok(kind) = fs::read_to_string(path.join("type")) else {
            return false;
        };
        if !kind.trim().eq_ignore_ascii_case("battery") {
            return false;
        }
        fs::read_to_string(path.join("status"))
            .map(|status| status.trim().eq_ignore_ascii_case("discharging"))
            .unwrap_or(false)
    })
}

fn load_boolean_setting(path: &Path, default: bool) -> Result<bool> {
    match fs::read_to_string(path) {
        Ok(value) => match value.trim() {
            "enabled" => Ok(true),
            "disabled" => Ok(false),
            _ => bail!("invalid power setting in {}", path.display()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(default),
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}

fn save_boolean_setting(path: &Path, value: bool) -> Result<()> {
    let parent = path
        .parent()
        .context("power settings path must have a parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    write_private_config(path, if value { b"enabled\n" } else { b"disabled\n" })
}

#[cfg(test)]
mod tests {
    use super::{
        encode_hex, is_allowed_navigation_uri, is_http_url, is_supported_navigation_uri,
        is_supported_url, load_source_settings, normalize_tls_host, parse_opacity, parse_uri_query,
        save_source_settings, save_sources, tray_menu_layout, tray_menu_properties, SourceSettings,
    };
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn accepts_http_https_and_file_urls() {
        assert!(is_supported_url("http://example.com"));
        assert!(is_supported_url("https://example.com"));
        assert!(is_supported_url("file:///home/user/wallpaper.html"));
    }

    #[test]
    fn tray_menu_exports_open_and_quit_actions_with_filtered_properties() {
        let names = vec!["label".to_owned()];
        let layout = tray_menu_layout(0, 1, &names);
        assert_eq!(layout.type_().as_str(), "(ia{sv}av)");
        assert_eq!(layout.child_value(0).get::<i32>(), Some(0));

        let root_properties = layout
            .child_value(1)
            .get::<std::collections::HashMap<String, gtk::glib::Variant>>()
            .expect("root properties are a{sv}");
        assert!(root_properties.is_empty());

        let children = layout.child_value(2);
        assert_eq!(children.n_children(), 2);
        let open_item = children
            .child_value(0)
            .get::<gtk::glib::Variant>()
            .expect("menu child is a variant");
        assert_eq!(open_item.type_().as_str(), "(ia{sv}av)");
        assert_eq!(open_item.child_value(0).get::<i32>(), Some(1));
        let open_properties = open_item
            .child_value(1)
            .get::<std::collections::HashMap<String, gtk::glib::Variant>>()
            .expect("item properties are a{sv}");
        assert_eq!(
            open_properties
                .get("label")
                .and_then(|value| value.get::<String>()),
            Some("Open Controller".to_owned())
        );
        assert!(!open_properties.contains_key("enabled"));

        let quit_properties = tray_menu_properties(2, &[])
            .and_then(|value| value.get::<std::collections::HashMap<String, gtk::glib::Variant>>())
            .expect("quit action properties are available");
        assert_eq!(
            quit_properties
                .get("label")
                .and_then(|value| value.get::<String>()),
            Some("Quit Wallpaper".to_owned())
        );
        assert_eq!(tray_menu_layout(0, 0, &[]).child_value(2).n_children(), 0);
    }

    #[test]
    fn rejects_missing_or_unsupported_schemes() {
        assert!(!is_supported_url("example.com"));
        assert!(!is_supported_url("javascript://alert(1)"));
        assert!(!is_supported_url("https://"));
        assert!(!is_supported_url("data://text/html,hello"));
        assert!(!is_supported_url("https://example.com/a b"));
    }

    #[test]
    fn navigation_policy_rejects_external_protocols_and_malformed_uris() {
        assert!(is_supported_navigation_uri("https://example.com/path"));
        assert!(is_supported_navigation_uri("http://example.com/path"));
        assert!(is_supported_navigation_uri(
            "file:///home/user/wallpaper.html"
        ));
        assert!(is_supported_navigation_uri(
            "file://localhost/home/user/wallpaper.html"
        ));
        assert!(!is_supported_navigation_uri("https:///missing-host"));
        assert!(!is_supported_navigation_uri(
            "file://remote-host/share/page.html"
        ));
        assert!(!is_supported_navigation_uri("https://user@example.com/"));
        assert!(!is_supported_navigation_uri("javascript:alert(1)"));
        assert!(!is_supported_navigation_uri("mailto:user@example.com"));
        assert!(!is_supported_navigation_uri("not a uri"));
        assert!(is_http_url("https://example.com"));
        assert!(!is_http_url("file:///home/user/wallpaper.html"));
        assert!(is_allowed_navigation_uri(
            "https://other.example/path",
            Some("https://example.com/wallpaper")
        ));
        assert!(is_allowed_navigation_uri(
            "http://other.example/path",
            Some("https://example.com/wallpaper")
        ));
        assert!(!is_allowed_navigation_uri(
            "javascript:alert(1)",
            Some("https://example.com/wallpaper")
        ));
        assert!(is_allowed_navigation_uri(
            "file:///home/user/wallpaper.html#section",
            Some("file:///home/user/wallpaper.html")
        ));
        assert!(!is_allowed_navigation_uri(
            "file:///etc/passwd",
            Some("https://example.com")
        ));
        assert!(!is_allowed_navigation_uri(
            "file:///home/user/other.html",
            Some("file:///home/user/wallpaper.html")
        ));
    }

    #[test]
    fn tls_host_allowlist_requires_canonical_dns_names() {
        assert_eq!(
            normalize_tls_host(" Example.COM. ").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            normalize_tls_host("127.0.0.1").as_deref(),
            Some("127.0.0.1")
        );
        for invalid in [
            "",
            "example..com",
            ".example.com",
            "-example.com",
            "example-.com",
            "example.com:443",
            "example.com/other",
            "exämple.com",
        ] {
            assert!(
                normalize_tls_host(invalid).is_none(),
                "accepted {invalid:?}"
            );
        }
    }

    #[test]
    fn validates_opacity_range() {
        assert_eq!(parse_opacity("0.5").unwrap(), 0.5);
        assert_eq!(parse_opacity("0").unwrap(), 0.0);
        assert_eq!(parse_opacity("1").unwrap(), 1.0);
        assert!(parse_opacity("-0.1").is_err());
        assert!(parse_opacity("1.1").is_err());
        assert!(parse_opacity("NaN").is_err());
    }

    #[test]
    fn decodes_uri_query_parameters_and_utf8() {
        let params = parse_uri_query(
            "url=https%3A%2F%2Fexample.org%2F%3Fa%3D1%26b%3Dtwo+words&title=Caf%C3%A9",
        )
        .unwrap();
        assert_eq!(
            params.get("url").unwrap(),
            "https://example.org/?a=1&b=two words"
        );
        assert_eq!(params.get("title").unwrap(), "Café");
    }

    #[test]
    fn rejects_malformed_or_duplicate_uri_parameters() {
        assert!(parse_uri_query("url=%Q0").is_err());
        assert!(parse_uri_query("url=%E2%28%A1").is_err());
        assert!(parse_uri_query("url=one&url=two").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn writes_source_list_atomically_with_private_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let temp = std::env::temp_dir().join(format!(
            "linux-live-wallpaper-private-config-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp).unwrap();
        let path = temp.join("sources.txt");
        save_sources(&path, &["https://one.example".to_owned()]).unwrap();
        save_sources(
            &path,
            &[
                "https://one.example".to_owned(),
                "https://two.example".to_owned(),
            ],
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "https://one.example\nhttps://two.example\n"
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::read_dir(&temp).unwrap().count(),
            1,
            "temporary config files should be removed after replacement"
        );
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn preserves_legacy_settings_and_round_trips_titles() {
        let temp = std::env::temp_dir().join(format!(
            "linux-live-wallpaper-settings-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp).unwrap();
        let path = temp.join("settings.tsv");
        let legacy_url = "https://legacy.example";
        let titled_url = "https://title.example";
        fs::write(
            &path,
            format!(
                "{}\t1\t1\t0\t-\t-\t-\t-\n{}\t1\t1\t0\t-\t-\t-\t-\t{}\n",
                encode_hex(legacy_url.as_bytes()),
                encode_hex(titled_url.as_bytes()),
                encode_hex("Air traffic".as_bytes())
            ),
        )
        .unwrap();
        let defaults = SourceSettings {
            title: None,
            invert_colors: false,
            mute_audio: true,
            transparent_background: false,
            zoom: 1.0,
            opacity: 1.0,
            reload_seconds: 0,
            custom_css: None,
            custom_js: None,
            user_agent: None,
            monitor_connector: None,
        };
        let mut loaded = load_source_settings(&path, &defaults).unwrap();
        assert_eq!(loaded[legacy_url].title, None);
        assert_eq!(loaded[titled_url].title.as_deref(), Some("Air traffic"));
        assert!(!loaded[legacy_url].transparent_background);
        let titled = loaded.get_mut(titled_url).unwrap();
        titled.custom_css = Some("body { color: rebeccapurple; }".to_owned());
        titled.custom_js = Some("document.title = 'Traffic';".to_owned());
        titled.user_agent = Some("LinuxLiveWallpaperTest/1.0".to_owned());
        titled.monitor_connector = Some("DP-1".to_owned());
        titled.invert_colors = true;
        titled.mute_audio = false;
        titled.transparent_background = true;
        save_source_settings(&path, &loaded).unwrap();
        loaded = load_source_settings(&path, &defaults).unwrap();
        let titled = &loaded[titled_url];
        assert_eq!(titled.title.as_deref(), Some("Air traffic"));
        assert_eq!(
            titled.custom_css.as_deref(),
            Some("body { color: rebeccapurple; }")
        );
        assert_eq!(
            titled.custom_js.as_deref(),
            Some("document.title = 'Traffic';")
        );
        assert_eq!(
            titled.user_agent.as_deref(),
            Some("LinuxLiveWallpaperTest/1.0")
        );
        assert_eq!(titled.monitor_connector.as_deref(), Some("DP-1"));
        assert!(titled.invert_colors);
        assert!(!titled.mute_audio);
        assert!(titled.transparent_background);
        fs::remove_dir_all(temp).unwrap();
    }
}

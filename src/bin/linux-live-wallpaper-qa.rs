use gtk::prelude::*;
use std::cell::RefCell;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write as IoWrite;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const NATIVE_PLUGIN_ID: &str = "io.github.pskeffington.linux-live-wallpaper-webengine";
const SERVICE_NAME: &str = "linux-live-wallpaper.service";
const QML_RUNTIME_MARKER_PREFIX: &str = "Linux Live Wallpaper WebEngine QML: ";

fn main() {
    if std::env::args().any(|argument| argument == "--diagnose") {
        print!("{}", collect_diagnostics());
        return;
    }

    let app = gtk::Application::builder()
        .application_id("io.github.pskeffington.LinuxLiveWallpaper.QA")
        .build();
    app.connect_activate(build_window);
    app.run();
}

fn build_window(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Linux Live Wallpaper QA Companion")
        .default_width(820)
        .default_height(760)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);
    let heading = gtk::Label::new(Some("Test the live wallpaper in this Plasma session"));
    heading.add_css_class("title-2");
    heading.set_halign(gtk::Align::Start);
    root.append(&heading);
    let privacy_note = gtk::Label::new(Some(
        "Diagnostics omit saved website URLs and page contents. Visual checks are recorded only when you mark them.",
    ));
    privacy_note.set_wrap(true);
    privacy_note.set_halign(gtk::Align::Start);
    root.append(&privacy_note);

    let action_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let diagnose_button = gtk::Button::with_label("Run read-only diagnostics");
    let open_button = gtk::Button::with_label("Open controller");
    let restart_button = gtk::Button::with_label("Restart wallpaper service");
    let stop_button = gtk::Button::with_label("Stop service and restore wallpaper");
    let crash_button = gtk::Button::with_label("Test crash recovery…");
    for button in [
        &diagnose_button,
        &open_button,
        &restart_button,
        &stop_button,
    ] {
        action_row.append(button);
    }
    root.append(&action_row);
    let recovery_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    recovery_row.append(&crash_button);
    root.append(&recovery_row);

    let status = gtk::Label::new(Some("Ready. Run diagnostics before the manual checks."));
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let diagnostic_view = gtk::TextView::new();
    diagnostic_view.set_editable(false);
    diagnostic_view.set_cursor_visible(false);
    diagnostic_view.set_monospace(true);
    diagnostic_view.set_wrap_mode(gtk::WrapMode::WordChar);
    diagnostic_view
        .buffer()
        .set_text("No diagnostics collected yet.\n");
    let diagnostic_scroll = gtk::ScrolledWindow::builder()
        .min_content_height(210)
        .vexpand(true)
        .child(&diagnostic_view)
        .build();
    root.append(&diagnostic_scroll);

    let checklist_heading =
        gtk::Label::new(Some("Manual checks — tick only after observing the result"));
    checklist_heading.add_css_class("heading");
    checklist_heading.set_halign(gtk::Align::Start);
    root.append(&checklist_heading);
    let checklist = [
        "The configured live website renders across the desktop.",
        "Desktop icons, selection rectangles, and right-click menus stay above it and respond.",
        "Top and bottom panels or dock stay visible and usable.",
        "Closing the controller hides it while the wallpaper service keeps running.",
        "After the confirmed crash-recovery test, the wallpaper service restarts and renders again.",
        "Quitting the wallpaper restores the previous desktop wallpaper.",
        "After a fresh Plasma login, the configured wallpaper starts automatically.",
    ];
    let checks = checklist
        .iter()
        .map(|label| {
            let check = gtk::CheckButton::with_label(label);
            root.append(&check);
            (label.to_string(), check)
        })
        .collect::<Vec<_>>();

    let notes_label = gtk::Label::new(Some("Notes (avoid pasting private URLs or credentials)"));
    notes_label.set_halign(gtk::Align::Start);
    root.append(&notes_label);
    let notes = gtk::TextView::new();
    notes.set_wrap_mode(gtk::WrapMode::WordChar);
    notes.set_size_request(-1, 72);
    let notes_scroll = gtk::ScrolledWindow::builder()
        .min_content_height(72)
        .max_content_height(120)
        .child(&notes)
        .build();
    root.append(&notes_scroll);

    let report_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let export_button = gtk::Button::with_label("Export QA report");
    report_row.append(&export_button);
    root.append(&report_row);
    window.set_child(Some(&root));

    let last_diagnostics = Rc::new(RefCell::new(None::<String>));
    let diagnostics_buffer = diagnostic_view.buffer();
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        diagnose_button.connect_clicked(move |_| {
            run_job(
                diagnostics_buffer.clone(),
                status.clone(),
                latest.clone(),
                "Collecting read-only diagnostics…",
                collect_diagnostics,
            );
        });
    }
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        let buffer = diagnostic_view.buffer();
        let parent = window.clone();
        crash_button.connect_clicked(move |_| {
            let dialog = gtk::MessageDialog::builder()
                .transient_for(&parent)
                .modal(true)
                .message_type(gtk::MessageType::Warning)
                .buttons(gtk::ButtonsType::YesNo)
                .text("Test wallpaper crash recovery?")
                .secondary_text(
                    "This sends SIGKILL only to the wallpaper service's main process. The wallpaper may briefly disappear while systemd restores it.",
                )
                .build();
            let status = status.clone();
            let latest = latest.clone();
            let buffer = buffer.clone();
            dialog.connect_response(move |dialog, response| {
                if response == gtk::ResponseType::Yes {
                    run_job(
                        buffer.clone(),
                        status.clone(),
                        latest.clone(),
                        "Testing service crash recovery…",
                        || {
                            let action = simulate_crash_recovery();
                            format!("{action}\n\n{}", collect_diagnostics())
                        },
                    );
                }
                dialog.close();
            });
            dialog.present();
        });
    }
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        let buffer = diagnostic_view.buffer();
        open_button.connect_clicked(move |_| {
            run_job(
                buffer.clone(),
                status.clone(),
                latest.clone(),
                "Opening the existing controller…",
                || {
                    let action = run_command(
                        "gapplication",
                        &[
                            "action",
                            "io.github.pskeffington.LinuxLiveWallpaper",
                            "show-controller",
                        ],
                    );
                    format!("{action}\n\n{}", collect_diagnostics())
                },
            );
        });
    }
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        let buffer = diagnostic_view.buffer();
        restart_button.connect_clicked(move |_| {
            run_job(
                buffer.clone(),
                status.clone(),
                latest.clone(),
                "Restarting the wallpaper service…",
                || {
                    let action = run_command("systemctl", &["--user", "restart", SERVICE_NAME]);
                    format!("{action}\n\n{}", collect_diagnostics())
                },
            );
        });
    }
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        let buffer = diagnostic_view.buffer();
        let parent = window.clone();
        stop_button.connect_clicked(move |_| {
            let dialog = gtk::MessageDialog::builder()
                .transient_for(&parent)
                .modal(true)
                .message_type(gtk::MessageType::Warning)
                .buttons(gtk::ButtonsType::YesNo)
                .text("Stop the live wallpaper service?")
                .secondary_text("The service will restore the previous desktop wallpaper.")
                .build();
            let status = status.clone();
            let latest = latest.clone();
            let buffer = buffer.clone();
            dialog.connect_response(move |dialog, response| {
                if response == gtk::ResponseType::Yes {
                    run_job(
                        buffer.clone(),
                        status.clone(),
                        latest.clone(),
                        "Stopping the wallpaper service and restoring the previous wallpaper…",
                        || {
                            let action =
                                run_command("systemctl", &["--user", "stop", SERVICE_NAME]);
                            format!("{action}\n\n{}", collect_diagnostics())
                        },
                    );
                }
                dialog.close();
            });
            dialog.present();
        });
    }
    {
        let status = status.clone();
        let latest = last_diagnostics.clone();
        let notes = notes.buffer();
        export_button.connect_clicked(move |_| {
            let manual_checks = checks
                .iter()
                .map(|(label, check)| (label.as_str(), check.is_active()))
                .collect::<Vec<_>>();
            let note_text = buffer_text(&notes);
            match export_report(latest.borrow().as_deref(), &manual_checks, &note_text) {
                Ok(path) => status.set_text(&format!("Report saved to {}", path.display())),
                Err(error) => status.set_text(&format!("Could not export report: {error}")),
            }
        });
    }

    window.present();
}

fn run_job<F>(
    output: gtk::TextBuffer,
    status: gtk::Label,
    latest: Rc<RefCell<Option<String>>>,
    working_message: &'static str,
    job: F,
) where
    F: FnOnce() -> String + Send + 'static,
{
    status.set_text(working_message);
    let (sender, receiver) = mpsc::channel::<String>();
    thread::spawn(move || {
        let _ = sender.send(job());
    });
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        match receiver.try_recv() {
            Ok(result) => {
                latest.replace(Some(result.clone()));
                output.set_text(&result);
                status.set_text("Action finished. Review the output and update the manual checks.");
                gtk::glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                status.set_text("The diagnostic worker stopped unexpectedly.");
                gtk::glib::ControlFlow::Break
            }
        }
    });
}

const CRASH_SIGNAL_ARGS: &[&str] = &[
    "--user",
    "kill",
    "--kill-whom=main",
    "--signal=SIGKILL",
    SERVICE_NAME,
];

fn simulate_crash_recovery() -> String {
    match Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", SERVICE_NAME])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => {
            return format!(
                "Crash test not run: {SERVICE_NAME} is not active (systemctl exited with {}).",
                status.code().unwrap_or(-1)
            )
        }
        Err(error) => return format!("Crash test not run: could not check service state: {error}"),
    }

    match Command::new("systemctl").args(CRASH_SIGNAL_ARGS).output() {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return format!(
                "Crash test could not signal the wallpaper process (systemctl exited with {}): {detail}",
                output.status.code().unwrap_or(-1)
            );
        }
        Err(error) => return format!("Crash test could not run systemctl: {error}"),
    }

    for _ in 0..60 {
        if Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", SERVICE_NAME])
            .status()
            .is_ok_and(|status| status.success())
        {
            return format!(
                "PASS: systemd restarted {SERVICE_NAME} after its main process was killed."
            );
        }
        thread::sleep(Duration::from_millis(250));
    }
    format!(
        "FAIL: {SERVICE_NAME} did not become active within 15 seconds after its main process was killed."
    )
}

fn collect_diagnostics() -> String {
    let mut report = String::from("Linux Live Wallpaper QA diagnostics\n\n");
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unset".to_string());
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unset".to_string());
    let _ = writeln!(report, "Desktop: {desktop}\nSession type: {session}");

    let config = config_home().join("plasma-org.kde.plasma.desktop-appletsrc");
    match read_desktop_wallpapers(&config) {
        Ok(wallpapers) if wallpapers.is_empty() => {
            report.push_str("Desktop wallpapers: no desktop containments found\n");
        }
        Ok(wallpapers) => {
            report.push_str("Desktop wallpapers:\n");
            for (id, plugin) in wallpapers {
                let _ = writeln!(report, "  containment {id}: {plugin}");
            }
        }
        Err(error) => {
            let _ = writeln!(report, "Desktop wallpapers: error: {error}");
        }
    }

    let pause_state = config_home().join("linux-live-wallpaper/plasma-paused.txt");
    let pause_state_summary = read_pause_state(&pause_state);
    let _ = writeln!(report, "Controller pause state: {}", pause_state_summary);
    if let Some(hint) = pause_recovery_hint(pause_state_summary) {
        let _ = writeln!(report, "{hint}");
    }

    let autostart = config_home().join("autostart/linux-live-wallpaper-session.desktop");
    let _ = writeln!(
        report,
        "Autostart entry: {}",
        if autostart.is_file() {
            "installed"
        } else {
            "missing"
        }
    );
    let restore_record = config_home().join("linux-live-wallpaper/previous-plasma-wallpapers.tsv");
    let _ = writeln!(
        report,
        "Wallpaper restoration record: {}",
        if restore_record.is_file() {
            "present"
        } else {
            "none"
        }
    );
    let logout_failure = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from(".local/state"))
        .join("linux-live-wallpaper/logout-restore-failed");
    let _ = writeln!(
        report,
        "Previous logout restore: {}",
        if logout_failure.is_file() {
            "failure recorded"
        } else {
            "no recorded failure"
        }
    );
    let _ = writeln!(report, "Native plugin files: {}", native_plugin_status());
    let _ = writeln!(report, "Qt WebEngine QML: {}", webengine_status());
    let _ = writeln!(report, "qdbus6: {}", executable_status("qdbus6"));
    report.push_str("\nSystemd user service:\n");
    report.push_str(&run_command(
        "systemctl",
        &[
            "--user",
            "show",
            SERVICE_NAME,
            "-p",
            "Before",
            "-p",
            "PartOf",
            "-p",
            "Restart",
            "-p",
            "RestartUSec",
        ],
    ));
    report.push_str(&run_command(
        "systemctl",
        &[
            "--user",
            "show",
            SERVICE_NAME,
            "-p",
            "LoadState",
            "-p",
            "ActiveState",
            "-p",
            "SubState",
            "-p",
            "Result",
            "-p",
            "ExecMainStatus",
        ],
    ));
    report.push_str("\nPlasma scripting session check:\n");
    report.push_str(&run_command(
        "qdbus6",
        &[
            "org.kde.plasmashell",
            "/PlasmaShell",
            "org.kde.PlasmaShell.evaluateScript",
            "print(desktops().map(d => d.id + ':' + d.wallpaperPlugin).join('\\n'));",
        ],
    ));
    report.push_str("\nKDE tray registration check:\n");
    report.push_str(&run_command(
        "busctl",
        &[
            "--user",
            "get-property",
            "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher",
            "org.kde.StatusNotifierWatcher",
            "RegisteredStatusNotifierItems",
        ],
    ));
    report.push_str("\nPlasma renderer log summary:\n");
    report.push_str(&plasmashell_qml_error_summary());
    report.push_str("\nNote: source URLs, web page contents, screenshots, and raw log lines are excluded. Only aggregate renderer-warning counts are shown.\n");
    report
}

fn plasmashell_qml_error_summary() -> String {
    let mut command = Command::new("timeout");
    let output = command
        .args([
            "4s",
            "journalctl",
            "--user",
            "-b",
            "_COMM=plasmashell",
            "-p",
            "warning",
            "--no-pager",
        ])
        .output();
    let mut summary = match output {
        Ok(output) if output.status.success() => {
            summarize_plasmashell_logs(&String::from_utf8_lossy(&output.stdout))
        }
        Ok(output) => format!(
            "Plasma warning journal: unavailable (exit {})\n",
            output.status
        ),
        Err(error) => format!("Plasma warning journal: unavailable ({error})\n"),
    };
    summary.push_str(&plasmashell_runtime_marker_status());
    summary
}

fn plasmashell_runtime_marker_status() -> String {
    let Some(plugin_dir) = plugin_dirs()
        .into_iter()
        .find(|directory| directory.join("contents/ui/main.qml").is_file())
    else {
        return "QML runtime marker: unavailable (native wallpaper QML not found)\n".to_string();
    };
    let qml_path = plugin_dir.join("contents/ui/main.qml");
    let source = match fs::read_to_string(&qml_path) {
        Ok(source) => source,
        Err(_) => {
            return "QML runtime marker: unavailable (could not read installed QML)\n".to_string()
        }
    };
    let Some(expected_marker) = qml_runtime_marker(&source) else {
        return "QML runtime marker: unavailable (installed QML has no revision marker)\n"
            .to_string();
    };
    let modified = match fs::metadata(&qml_path).and_then(|metadata| metadata.modified()) {
        Ok(modified) => modified,
        Err(_) => {
            return "QML runtime marker: unavailable (could not date installed QML)\n".to_string()
        }
    };
    let Ok(modified_since_epoch) = modified.duration_since(UNIX_EPOCH) else {
        return "QML runtime marker: unavailable (installed QML timestamp is invalid)\n"
            .to_string();
    };
    let since = format!(
        "@{}.{:09}",
        modified_since_epoch.as_secs(),
        modified_since_epoch.subsec_nanos()
    );
    let output = Command::new("timeout")
        .args([
            "4s",
            "journalctl",
            "--user",
            "-b",
            "_COMM=plasmashell",
            "--since",
            &since,
            "--grep=Linux Live Wallpaper WebEngine QML:",
            "--no-pager",
        ])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            format_runtime_marker_status(&String::from_utf8_lossy(&output.stdout), &expected_marker)
        }
        Ok(output) => format!(
            "QML runtime marker: unavailable (journal query exit {})\n",
            output.status
        ),
        Err(_) => "QML runtime marker: unavailable (could not query Plasma journal)\n".to_string(),
    }
}

fn qml_runtime_marker(source: &str) -> Option<String> {
    let start = source.find(QML_RUNTIME_MARKER_PREFIX)? + QML_RUNTIME_MARKER_PREFIX.len();
    let marker = source[start..].split('"').next()?.trim();
    (!marker.is_empty()).then(|| marker.to_string())
}

fn format_runtime_marker_status(log_lines: &str, expected_marker: &str) -> String {
    let expected_message = format!("{QML_RUNTIME_MARKER_PREFIX}{expected_marker}");
    let current_count = log_lines
        .lines()
        .filter(|line| line.contains(&expected_message))
        .count();
    if current_count > 0 {
        format!(
            "QML runtime marker: matches installed QML since its last update ({current_count} instance(s))\n"
        )
    } else if log_lines
        .lines()
        .any(|line| line.contains(QML_RUNTIME_MARKER_PREFIX))
    {
        "QML runtime marker: stale revision observed since the last QML update; reload the Plasma wallpaper package\n".to_string()
    } else {
        "QML runtime marker: not observed since the last QML update; Plasma may not have loaded the installed QML yet\n".to_string()
    }
}

fn summarize_plasmashell_logs(contents: &str) -> String {
    let mut plugin_warnings = 0;
    let mut qml_warnings = 0;
    let mut webengine_warnings = 0;
    for line in contents.lines() {
        let line = line.to_ascii_lowercase();
        let warning = line.contains("error")
            || line.contains("failed")
            || line.contains("not installed")
            || line.contains("not found");
        if warning && line.contains(NATIVE_PLUGIN_ID) {
            plugin_warnings += 1;
        }
        if warning && (line.contains("qml") || line.contains("module")) {
            qml_warnings += 1;
        }
        if warning && line.contains("webengine") {
            webengine_warnings += 1;
        }
    }
    format!(
        "Native plugin warning matches: {plugin_warnings}\nQML/module warning matches: {qml_warnings}\nQt WebEngine warning matches: {webengine_warnings}\n"
    )
}

fn read_desktop_wallpapers(path: &Path) -> Result<Vec<(String, String)>, String> {
    let contents = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut current_id = None::<String>;
    let mut desktop_plugin = false;
    let mut wallpaper = None::<String>;
    let mut result = Vec::new();
    let save = |result: &mut Vec<(String, String)>,
                id: &Option<String>,
                is_desktop: bool,
                wallpaper: &Option<String>| {
        if is_desktop {
            if let (Some(id), Some(wallpaper)) = (id, wallpaper) {
                result.push((id.clone(), wallpaper.clone()));
            }
        }
    };
    for line in contents.lines() {
        if line.starts_with('[') {
            save(&mut result, &current_id, desktop_plugin, &wallpaper);
            current_id = line
                .strip_prefix("[Containments][")
                .and_then(|value| value.strip_suffix(']'))
                .filter(|value| value.parse::<u32>().is_ok())
                .map(str::to_owned);
            desktop_plugin = false;
            wallpaper = None;
            continue;
        }
        if current_id.is_none() {
            continue;
        }
        if matches!(
            line,
            "plugin=org.kde.plasma.folder" | "plugin=org.kde.desktopcontainment"
        ) {
            desktop_plugin = true;
        } else if let Some(value) = line.strip_prefix("wallpaperplugin=") {
            wallpaper = Some(value.to_owned());
        }
    }
    save(&mut result, &current_id, desktop_plugin, &wallpaper);
    Ok(result)
}

fn native_plugin_status() -> &'static str {
    if plugin_dirs().iter().any(|directory| {
        [
            "metadata.json",
            "contents/ui/main.qml",
            "contents/ui/config.qml",
            "contents/config/main.xml",
        ]
        .iter()
        .all(|file| directory.join(file).is_file())
    }) {
        "complete"
    } else {
        "incomplete"
    }
}

fn plugin_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(PathBuf::from(data_home));
    } else if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share"));
    }
    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        roots.extend(std::env::split_paths(&data_dirs));
    }
    roots.extend([
        PathBuf::from("/usr/local/share"),
        PathBuf::from("/usr/share"),
    ]);
    roots
        .into_iter()
        .map(|root| root.join("plasma/wallpapers").join(NATIVE_PLUGIN_ID))
        .collect()
}

fn webengine_status() -> &'static str {
    let mut roots = std::env::var_os("QML2_IMPORT_PATH")
        .map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default();
    roots.extend([
        PathBuf::from("/usr/lib/qt6/qml"),
        PathBuf::from("/usr/lib64/qt6/qml"),
        PathBuf::from("/usr/local/lib/qt6/qml"),
    ]);
    if roots
        .iter()
        .any(|root| root.join("QtWebEngine/qmldir").is_file())
    {
        "available"
    } else {
        "missing"
    }
}

fn executable_status(program: &str) -> &'static str {
    if std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .any(|directory| directory.join(program).is_file())
    {
        "available"
    } else {
        "missing"
    }
}

fn run_command(program: &str, args: &[&str]) -> String {
    let mut command = Command::new("timeout");
    command.arg("4s").arg(program).args(args);
    match command.output() {
        Ok(output) => format_output(program, output),
        Err(error) => format!("{program}: could not run command: {error}\n"),
    }
}

fn format_output(program: &str, output: Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let mut result = String::new();
    if output.status.success() {
        let _ = writeln!(result, "{stdout}");
    } else {
        let _ = writeln!(result, "{program} exited with {}", output.status);
        if !stderr.is_empty() {
            let _ = writeln!(result, "{stderr}");
        }
        if !stdout.is_empty() {
            let _ = writeln!(result, "{stdout}");
        }
    }
    result
}

fn read_pause_state(path: &Path) -> &'static str {
    match fs::read_to_string(path) {
        Ok(value) if value.trim() == "enabled" => "paused (black overlay requested)",
        Ok(value) if value.trim() == "disabled" => "resumed",
        Ok(_) => "unknown (invalid saved state)",
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            "not recorded (defaults to resumed)"
        }
        Err(_) => "unavailable (could not read saved state)",
    }
}

fn pause_recovery_hint(state: &str) -> Option<&'static str> {
    (state == "paused (black overlay requested)").then_some(
        "If the pause is unintended, resume without opening the controller: gapplication action io.github.pskeffington.LinuxLiveWallpaper toggle-pause",
    )
}

fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}

fn export_report(
    diagnostics: Option<&str>,
    checks: &[(&str, bool)],
    notes: &str,
) -> Result<PathBuf, String> {
    let state_home = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .ok_or_else(|| "XDG_STATE_HOME and HOME are both unset".to_string())?;
    let report_dir = state_home.join("linux-live-wallpaper/qa");
    fs::create_dir_all(&report_dir).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    fs::set_permissions(&report_dir, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    let generated = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let timestamp = generated.as_secs();
    let path = report_dir.join(format!("qa-report-{}.md", generated.as_nanos()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut report = options.open(&path).map_err(|error| error.to_string())?;
    writeln!(
        report,
        "# Linux Live Wallpaper QA report\n\nGenerated: {timestamp}\n"
    )
    .map_err(|error| error.to_string())?;
    writeln!(report, "## Manual checks\n").map_err(|error| error.to_string())?;
    for (label, passed) in checks {
        writeln!(report, "- [{}] {label}", if *passed { "x" } else { " " })
            .map_err(|error| error.to_string())?;
    }
    writeln!(report, "\n## Diagnostics\n\n```text").map_err(|error| error.to_string())?;
    report
        .write_all(
            diagnostics
                .unwrap_or("No diagnostics collected.\n")
                .as_bytes(),
        )
        .map_err(|error| error.to_string())?;
    writeln!(report, "```\n\n## Tester notes\n\n{notes}").map_err(|error| error.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{
        export_report, format_runtime_marker_status, pause_recovery_hint, qml_runtime_marker,
        read_desktop_wallpapers, read_pause_state, summarize_plasmashell_logs, CRASH_SIGNAL_ARGS,
        NATIVE_PLUGIN_ID, SERVICE_NAME,
    };
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn diagnostics_only_report_desktop_containments() {
        let directory = std::env::temp_dir().join(format!(
            "linux-live-wallpaper-qa-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let config = directory.join("plasma-org.kde.plasma.desktop-appletsrc");
        fs::write(
            &config,
            format!(
                "[Containments][42]\nplugin=org.kde.plasma.folder\nwallpaperplugin={NATIVE_PLUGIN_ID}\n\n[Containments][43]\nplugin=org.kde.panel\nwallpaperplugin=org.kde.image\n"
            ),
        )
        .unwrap();

        assert_eq!(
            read_desktop_wallpapers(&config).unwrap(),
            vec![("42".to_owned(), NATIVE_PLUGIN_ID.to_owned())]
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn pause_state_diagnostics_explain_the_black_overlay_without_exposing_file_contents() {
        let directory = std::env::temp_dir().join(format!(
            "linux-live-wallpaper-pause-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let state = directory.join("plasma-paused.txt");
        assert_eq!(
            read_pause_state(&state),
            "not recorded (defaults to resumed)"
        );
        fs::write(&state, "enabled\n").unwrap();
        assert_eq!(read_pause_state(&state), "paused (black overlay requested)");
        fs::write(&state, "disabled\n").unwrap();
        assert_eq!(read_pause_state(&state), "resumed");
        fs::write(&state, "private value\n").unwrap();
        assert_eq!(read_pause_state(&state), "unknown (invalid saved state)");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn pause_recovery_hint_only_offers_toggle_for_a_confirmed_paused_state() {
        assert!(pause_recovery_hint("paused (black overlay requested)")
            .is_some_and(|hint| hint.contains("gapplication action")));
        assert_eq!(pause_recovery_hint("resumed"), None);
        assert_eq!(pause_recovery_hint("unknown (invalid saved state)"), None);
    }

    #[test]
    fn exported_report_uses_private_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let directory = std::env::temp_dir().join(format!(
            "linux-live-wallpaper-qa-report-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let previous = std::env::var_os("XDG_STATE_HOME");
        std::env::set_var("XDG_STATE_HOME", &directory);

        let report = export_report(None, &[("test passed", true)], "private test note").unwrap();
        assert_eq!(
            fs::metadata(&report).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(report.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );

        if let Some(previous) = previous {
            std::env::set_var("XDG_STATE_HOME", previous);
        } else {
            std::env::remove_var("XDG_STATE_HOME");
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn renderer_log_summary_reports_counts_without_log_content() {
        let summary = summarize_plasmashell_logs(&format!(
            "QML module failed for {NATIVE_PLUGIN_ID} at https://private.example/path\n"
        ));
        assert!(summary.contains("Native plugin warning matches: 1"));
        assert!(summary.contains("QML/module warning matches: 1"));
        assert!(!summary.contains("private.example"));
        assert!(!summary.contains("https://"));
    }

    #[test]
    fn installed_qml_revision_is_read_from_its_runtime_marker() {
        let source = r#"Component.onCompleted: console.info("Linux Live Wallpaper WebEngine QML: abc123; imperative URL sync enabled")"#;
        assert_eq!(
            qml_runtime_marker(source).as_deref(),
            Some("abc123; imperative URL sync enabled")
        );
        assert_eq!(
            qml_runtime_marker("Component.onCompleted: activeSource.reload()"),
            None
        );
    }

    #[test]
    fn runtime_marker_summary_distinguishes_current_stale_and_missing_revisions() {
        let current = format!("Linux Live Wallpaper WebEngine QML: expected-revision");
        let stale = "Linux Live Wallpaper WebEngine QML: old-revision";
        assert!(format_runtime_marker_status(&current, "expected-revision")
            .contains("matches installed QML"));
        assert!(format_runtime_marker_status(stale, "expected-revision")
            .contains("stale revision observed"));
        assert!(format_runtime_marker_status("", "expected-revision")
            .contains("not observed since the last QML update"));

        let private_log = format!(
            "Linux Live Wallpaper WebEngine QML: old-revision; https://private.example/path"
        );
        let summary = format_runtime_marker_status(&private_log, "expected-revision");
        assert!(summary.contains("stale revision observed"));
        assert!(!summary.contains("private.example"));
        assert!(!summary.contains("https://"));
    }

    #[test]
    fn crash_test_targets_only_the_wallpaper_service_main_process() {
        assert_eq!(
            CRASH_SIGNAL_ARGS,
            [
                "--user",
                "kill",
                "--kill-whom=main",
                "--signal=SIGKILL",
                SERVICE_NAME,
            ]
        );
    }
}

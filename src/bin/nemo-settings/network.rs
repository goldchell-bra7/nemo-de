use gtk::{gio, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::ffi::OsStr;

struct AccessPoint {
    active: bool,
    bssid: String,
    name: String,
    signal: String,
    security: String,
    device: String,
}

fn fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            fields.last_mut().unwrap().push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == ':' {
            fields.push(String::new());
        } else {
            fields.last_mut().unwrap().push(ch);
        }
    }
    fields
}

async fn command(args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut flags = gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE;
    if input.is_some() {
        flags |= gio::SubprocessFlags::STDIN_PIPE;
    }
    let argv = args.iter().map(OsStr::new).collect::<Vec<_>>();
    let launcher = gio::SubprocessLauncher::new(flags);
    launcher.setenv("LC_ALL", "C", true);
    let process = launcher.spawn(&argv).map_err(|error| error.to_string())?;
    let (out, err) = process
        .communicate_utf8_future(input.map(str::to_owned))
        .await
        .map_err(|error| error.to_string())?;
    if process.is_successful() {
        Ok(out.map(|text| text.to_string()).unwrap_or_default())
    } else if input.is_some() {
        Err("Could not connect. Check the Wi-Fi password or open Network tools.".into())
    } else {
        let error = err.as_deref().unwrap_or_default().trim();
        Err(if error.is_empty() {
            "The network command failed.".into()
        } else {
            error.into()
        })
    }
}

#[derive(Clone)]
struct NetworkWindow {
    content: gtk::Box,
    controls: gtk::Box,
    status: gtk::Label,
}

impl NetworkWindow {
    fn weak_view(&self) -> impl Fn() -> Option<Self> + 'static {
        let content = self.content.downgrade();
        let controls = self.controls.downgrade();
        let status = self.status.downgrade();
        move || {
            Some(Self {
                content: content.upgrade()?,
                controls: controls.upgrade()?,
                status: status.upgrade()?,
            })
        }
    }

    fn load(&self, rescan: bool) {
        self.controls.set_sensitive(false);
        self.status.set_text("Reading network status…");
        let view = self.clone();
        glib::spawn_future_local(async move {
            let result = view.refresh(rescan).await;
            view.status.set_text(&result.err().unwrap_or_default());
            view.controls.set_sensitive(true);
        });
    }

    async fn refresh(&self, rescan: bool) -> Result<(), String> {
        let managed = nemo_de::service_is_running("org.freedesktop.NetworkManager")
            && glib::find_program_in_path("nmcli").is_some();
        let interfaces = command(&["ip", "-brief", "address"], None).await?;
        let devices = if managed {
            command(
                &[
                    "nmcli",
                    "-t",
                    "-f",
                    "DEVICE,TYPE,STATE,CONNECTION",
                    "device",
                    "status",
                ],
                None,
            )
            .await?
        } else {
            String::new()
        };
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        for line in interfaces.lines() {
            let mut parts = line.split_whitespace();
            let Some(device) = parts.next() else { continue };
            if device == "lo" {
                continue;
            }
            let state = parts.next().unwrap_or_default();
            let addresses = parts.collect::<Vec<_>>().join(" · ");
            let profile = devices
                .lines()
                .map(fields)
                .find_map(|row| match row.as_slice() {
                    [name, _, _, connection]
                        if name == device && !connection.is_empty() && connection != "--" =>
                    {
                        Some(connection.clone())
                    }
                    _ => None,
                });
            self.content.append(&super::settings_label(&format!(
                "{device} · {}\n{}",
                profile.as_deref().unwrap_or(state),
                if addresses.is_empty() {
                    "No address"
                } else {
                    &addresses
                },
            )));
        }
        if !managed {
            return Ok(());
        }

        if !devices
            .lines()
            .map(fields)
            .any(|row| row.get(1).is_some_and(|kind| kind == "wifi"))
        {
            return Ok(());
        }
        self.content
            .append(&super::settings_label("Wi-Fi networks"));
        let aps = command(
            &[
                "nmcli",
                "--wait",
                "12",
                "-t",
                "-f",
                "IN-USE,BSSID,SSID,SIGNAL,SECURITY,DEVICE",
                "device",
                "wifi",
                "list",
                "--rescan",
                if rescan { "yes" } else { "auto" },
            ],
            None,
        )
        .await?;
        let mut count = 0;
        for line in aps.lines() {
            if let Ok([active, bssid, name, signal, security, device]) =
                <[String; 6]>::try_from(fields(line))
            {
                // Rows without a name are hidden networks.
                if !name.is_empty() {
                    count += 1;
                    self.add_access_point(AccessPoint {
                        active: active == "*",
                        bssid,
                        name,
                        signal,
                        security,
                        device,
                    });
                }
            }
        }
        if count == 0 {
            self.content
                .append(&super::settings_label("No visible networks."));
        }
        Ok(())
    }

    fn add_access_point(&self, ap: AccessPoint) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let details = super::settings_label(&format!(
            "{}\n{}% · {}",
            ap.name,
            ap.signal,
            if ap.security == "--" || ap.security.is_empty() {
                "Open"
            } else {
                &ap.security
            }
        ));
        details.set_hexpand(true);
        row.append(&details);
        let button = gtk::Button::with_label(if ap.active { "Disconnect" } else { "Connect" });
        button.set_valign(gtk::Align::Center);
        let section = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let weak_section = section.downgrade();
        let view = self.weak_view();
        button.connect_clicked(move |_| {
            let Some(view) = view() else { return };
            if ap.active {
                view.change(
                    vec!["device".into(), "disconnect".into(), ap.device.clone()],
                    None,
                );
            } else if ap.security == "--" || ap.security.is_empty() {
                view.connect_wifi(&ap.bssid, &ap.device, None);
            } else {
                if let Some(section) = weak_section.upgrade() {
                    if section.first_child() == section.last_child() {
                        view.add_password_entry(&section, &ap);
                    }
                }
            }
        });
        row.append(&button);
        section.append(&row);
        self.content.append(&section);
    }

    fn add_password_entry(&self, section: &gtk::Box, ap: &AccessPoint) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let entry = gtk::PasswordEntry::builder()
            .placeholder_text("Password (blank for saved network)")
            .show_peek_icon(true)
            .hexpand(true)
            .build();
        let submit = gtk::Button::with_label("Join");
        let view = self.weak_view();
        let bssid = ap.bssid.clone();
        let device = ap.device.clone();
        let weak_entry = entry.downgrade();
        submit.connect_clicked(move |_| {
            if let (Some(view), Some(entry)) = (view(), weak_entry.upgrade()) {
                let password = entry.text();
                let input = (!password.is_empty()).then(|| format!("{password}\n"));
                entry.set_text("");
                view.connect_wifi(&bssid, &device, input);
            }
        });
        let weak_submit = submit.downgrade();
        entry.connect_activate(move |_| {
            if let Some(submit) = weak_submit.upgrade() {
                submit.emit_clicked();
            }
        });
        row.append(&entry);
        row.append(&submit);
        section.append(&row);
        entry.grab_focus();
    }

    fn connect_wifi(&self, bssid: &str, device: &str, input: Option<String>) {
        let mut args = Vec::new();
        if input.is_some() {
            args.push("--ask".into());
        }
        args.extend(["device", "wifi", "connect", bssid, "ifname", device].map(str::to_owned));
        self.change(args, input);
    }

    fn change(&self, args: Vec<String>, input: Option<String>) {
        self.controls.set_sensitive(false);
        self.status.set_text("Updating connection…");
        let view = self.clone();
        glib::spawn_future_local(async move {
            let mut argv = vec!["nmcli", "--wait", "30"];
            argv.extend(args.iter().map(String::as_str));
            let result = command(&argv, input.as_deref()).await;
            let refresh = view.refresh(false).await;
            view.status
                .set_text(&result.and(refresh).err().unwrap_or_default());
            view.controls.set_sensitive(true);
        });
    }
}

fn content(compact: bool) -> (gtk::Box, NetworkWindow, gtk::Box) {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let controls = gtk::Box::new(gtk::Orientation::Vertical, 10);
    controls.set_vexpand(true);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let refresh = gtk::Button::with_label("Refresh");
    toolbar.append(&refresh);
    controls.append(&toolbar);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .propagate_natural_height(compact)
        .max_content_height(if compact { 220 } else { -1 })
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    controls.append(&scroll);
    root.append(&controls);
    let status = super::settings_label("");
    root.append(&status);
    let view = NetworkWindow {
        content,
        controls,
        status,
    };
    let weak_view = view.weak_view();
    refresh.connect_clicked(move |_| {
        if let Some(view) = weak_view() {
            view.load(true);
        }
    });
    (root, view, toolbar)
}

pub fn settings_page() -> gtk::Box {
    let page = super::settings_page("Network");
    let (root, view, toolbar) = content(false);
    let advanced = gtk::Button::with_label("Network tools");
    toolbar.append(&advanced);
    let status = view.status.clone();
    advanced.connect_clicked(move |_| {
        if let Err(error) = std::process::Command::new("nemo-de")
            .arg("network-tools")
            .spawn()
        {
            status.set_text(&error.to_string());
        }
    });
    page.append(&root);
    let weak_view = view.weak_view();
    page.connect_map(move |_| {
        if let Some(view) = weak_view() {
            view.load(false);
        }
    });
    page
}

pub fn run_popup() {
    let app = gtk::Application::new(Some("org.nemode.Network"), Default::default());
    app.connect_activate(|app| {
        if let Some(window) = app.windows().first() {
            window.close();
            return;
        }
        let config = nemo_de::load_config().unwrap_or_default();
        let theme = config.gtk_theme.to_ascii_lowercase();
        let dark = theme.contains("dark") || (config.theme == "dark" && !theme.contains("light"));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_theme_name(Some(&config.gtk_theme));
            settings.set_gtk_application_prefer_dark_theme(dark);
            settings.set_gtk_icon_theme_name(Some(&config.icon_theme));
        }
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Network")
            .decorated(false)
            .build();
        window.init_layer_shell();
        window.set_namespace("nemo-network");
        window.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.add_css_class("nemo-network-surface");
        let (background, foreground, border) = if dark {
            ("#292a2d", "#eeeeef", "#55565a")
        } else {
            ("#fafafa", "#242426", "#d5d5d8")
        };
        let css = gtk::CssProvider::new();
        css.load_from_data(&format!(
            "window.nemo-network-surface {{ background: transparent; box-shadow: none; }}
             .nemo-network-card {{ padding: 12px; border: 1px solid {border};
                 border-radius: 12px; background-color: {background}; color: {foreground}; }}"
        ));
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let surface = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("nemo-network-card");
        card.set_halign(gtk::Align::End);
        card.set_valign(gtk::Align::Start);
        card.set_margin_top(38);
        card.set_margin_end(92);
        card.set_width_request(330);
        let title = super::settings_label("Network");
        title.add_css_class("title-3");
        card.append(&title);
        let (root, view, toolbar) = content(true);
        let settings = gtk::Button::with_label("Network Settings");
        toolbar.append(&settings);
        let weak_window = window.downgrade();
        let status = view.status.clone();
        settings.connect_clicked(move |_| {
            match std::process::Command::new("nemo-settings")
                .arg("--network-page")
                .spawn()
            {
                Ok(_) => {
                    if let Some(window) = weak_window.upgrade() {
                        window.close();
                    }
                }
                Err(error) => status.set_text(&error.to_string()),
            }
        });
        card.append(&root);
        surface.append(&card);
        let outside = gtk::GestureClick::new();
        outside.set_button(0);
        outside.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak_surface = surface.downgrade();
        let weak_card = card.downgrade();
        let weak_window = window.downgrade();
        outside.connect_pressed(move |gesture, _, x, y| {
            let (Some(surface), Some(card), Some(window)) = (
                weak_surface.upgrade(),
                weak_card.upgrade(),
                weak_window.upgrade(),
            ) else {
                return;
            };
            if surface
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|widget| widget == card || widget.is_ancestor(&card))
            {
                return;
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            window.close();
        });
        surface.add_controller(outside);
        window.set_child(Some(&surface));
        let keys = gtk::EventControllerKey::new();
        let weak_window = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                if let Some(window) = weak_window.upgrade() {
                    window.close();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        window.present();
        view.load(false);
    });
    app.run_with_args(&[] as &[&str]);
}

#[cfg(test)]
mod tests {
    use super::fields;

    #[test]
    fn terse_fields_keep_escaped_bssids_and_ssids() {
        assert_eq!(
            fields(r"*:00\:11\:22\:33\:44\:55:Name\:A\\B:78:WPA2:wlan0"),
            ["*", "00:11:22:33:44:55", r"Name:A\B", "78", "WPA2", "wlan0"]
        );
    }
}

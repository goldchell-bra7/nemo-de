use gtk::{gio, glib, prelude::*};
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
    window: glib::WeakRef<gtk::ApplicationWindow>,
    content: gtk::Box,
    controls: gtk::Box,
    status: gtk::Label,
}

impl NetworkWindow {
    fn weak_view(&self) -> impl Fn() -> Option<Self> + 'static {
        let window = self.window.clone();
        let content = self.content.downgrade();
        let controls = self.controls.downgrade();
        let status = self.status.downgrade();
        move || {
            Some(Self {
                window: window.clone(),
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
                    [name, _, _, connection] if name == device && !connection.is_empty() && connection != "--" => {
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
                view.password_dialog(&ap);
            }
        });
        row.append(&button);
        self.content.append(&row);
    }

    fn password_dialog(&self, ap: &AccessPoint) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let dialog = gtk::Dialog::builder()
            .title(&ap.name)
            .transient_for(&window)
            .modal(true)
            .build();
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.add_button("Connect", gtk::ResponseType::Accept);
        dialog.set_default_response(gtk::ResponseType::Accept);
        let entry = gtk::PasswordEntry::builder()
            .placeholder_text("Password")
            .show_peek_icon(true)
            .activates_default(true)
            .build();
        let body = dialog.content_area();
        body.set_spacing(8);
        body.set_margin_top(12);
        body.set_margin_bottom(12);
        body.set_margin_start(12);
        body.set_margin_end(12);
        body.append(&super::settings_label(
            "Leave blank to use a saved connection.",
        ));
        body.append(&entry);
        let view = self.clone();
        let bssid = ap.bssid.clone();
        let device = ap.device.clone();
        let password_entry = entry.clone();
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                let password = password_entry.text();
                let input = (!password.is_empty()).then(|| format!("{password}\n"));
                password_entry.set_text("");
                view.connect_wifi(&bssid, &device, input);
            }
            dialog.close();
        });
        dialog.present();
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

pub fn run() {
    let app = gtk::Application::builder()
        .application_id("org.nemode.Network")
        .build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        if let (Ok(config), Some(settings)) = (nemo_de::load_config(), gtk::Settings::default()) {
            settings.set_gtk_theme_name(Some(&config.gtk_theme));
            settings.set_gtk_application_prefer_dark_theme(config.theme == "dark");
            settings.set_gtk_icon_theme_name(Some(&config.icon_theme));
        }
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Network")
            .default_width(420)
            .default_height(360)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(16);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        let controls = gtk::Box::new(gtk::Orientation::Vertical, 12);
        controls.set_vexpand(true);
        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let refresh = gtk::Button::with_label("Refresh");
        let advanced = gtk::Button::with_label("Network tools");
        toolbar.append(&refresh);
        toolbar.append(&advanced);
        controls.append(&toolbar);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let scroll = gtk::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&content)
            .build();
        controls.append(&scroll);
        root.append(&controls);
        let status = super::settings_label("");
        root.append(&status);
        window.set_child(Some(&root));

        let view = NetworkWindow {
            window: window.downgrade(),
            content,
            controls,
            status,
        };
        let refresh_view = view.weak_view();
        refresh.connect_clicked(move |_| {
            if let Some(view) = refresh_view() {
                view.load(true);
            }
        });
        let status = view.status.clone();
        advanced.connect_clicked(move |_| {
            if let Err(error) = std::process::Command::new("nemo-de")
                .arg("network-tools")
                .spawn()
            {
                status.set_text(&error.to_string());
            }
        });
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

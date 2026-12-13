use gtk::glib::variant::ObjectPath;
use gtk::{gio, glib, prelude::*};
use std::collections::BTreeMap;
use std::time::Duration;

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
type Properties = BTreeMap<String, glib::Variant>;
type Objects = BTreeMap<ObjectPath, BTreeMap<String, Properties>>;

async fn call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<&glib::Variant>,
) -> Result<glib::Variant, String> {
    bus.call_future(
        Some("org.bluez"),
        path,
        interface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        30_000,
    )
    .await
    .map_err(|error| error.to_string())
}

fn property<T: glib::variant::FromVariant>(properties: &Properties, name: &str) -> Option<T> {
    properties.get(name)?.get()
}

#[derive(Clone)]
struct View {
    list: gtk::Box,
    controls: gtk::Box,
    status: gtk::Label,
    compact: bool,
}

#[derive(Clone)]
enum Operation {
    Power(ObjectPath, bool),
    Scan(ObjectPath),
    Device(ObjectPath, &'static str),
    Forget(ObjectPath, ObjectPath),
}

impl View {
    fn weak_view(&self) -> impl Fn() -> Option<Self> + 'static {
        let list = self.list.downgrade();
        let controls = self.controls.downgrade();
        let status = self.status.downgrade();
        let compact = self.compact;
        move || {
            Some(Self {
                list: list.upgrade()?,
                controls: controls.upgrade()?,
                status: status.upgrade()?,
                compact,
            })
        }
    }

    fn update(&self, operation: Option<Operation>) {
        self.controls.set_sensitive(false);
        self.status
            .set_text(if matches!(operation, Some(Operation::Scan(_))) {
                "Searching for devices…"
            } else {
                "Reading Bluetooth status…"
            });
        let view = self.clone();
        glib::spawn_future_local(async move {
            let result = view.update_devices(operation).await;
            view.status.set_text(&result.err().unwrap_or_default());
            view.controls.set_sensitive(true);
        });
    }

    async fn update_devices(&self, operation: Option<Operation>) -> Result<(), String> {
        let bus = gio::bus_get_future(gio::BusType::System)
            .await
            .map_err(|error| error.to_string())?;
        let result = match operation {
            Some(Operation::Power(path, powered)) => call(
                &bus,
                &path,
                PROPERTIES,
                "Set",
                Some(&(ADAPTER, "Powered", powered.to_variant()).to_variant()),
            )
            .await
            .map(|_| ()),
            Some(Operation::Scan(path)) => {
                call(&bus, &path, ADAPTER, "StartDiscovery", None).await?;
                glib::timeout_future(Duration::from_secs(8)).await;
                call(&bus, &path, ADAPTER, "StopDiscovery", None)
                    .await
                    .map(|_| ())
            }
            Some(Operation::Device(path, "Pair")) => self.pair(&bus, &path).await,
            Some(Operation::Device(path, method)) => {
                call(&bus, &path, DEVICE, method, None).await.map(|_| ())
            }
            Some(Operation::Forget(adapter, device)) => call(
                &bus,
                &adapter,
                ADAPTER,
                "RemoveDevice",
                Some(&(device,).to_variant()),
            )
            .await
            .map(|_| ()),
            None => Ok(()),
        };
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let reply = match call(
            &bus,
            "/",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
            None,
        )
        .await
        {
            Ok(reply) => reply,
            Err(_) if !nemo_de::service_is_running("org.bluez") => {
                self.list
                    .append(&super::settings_label("BlueZ is not running."));
                return result;
            }
            Err(error) => return Err(error),
        };
        let (objects,) = reply
            .get::<(Objects,)>()
            .ok_or("Unexpected BlueZ response.")?;
        self.show_devices(&objects);
        result
    }

    async fn pair(&self, bus: &gio::DBusConnection, device: &ObjectPath) -> Result<(), String> {
        let parent = self
            .list
            .root()
            .and_downcast::<gtk::Window>()
            .ok_or("Bluetooth settings are closed.")?;
        let owner = bus
            .call_future(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetNameOwner",
                Some(&("org.bluez",).to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                1_000,
            )
            .await
            .map_err(|error| error.to_string())?
            .get::<(String,)>()
            .ok_or("Unexpected BlueZ owner.")?
            .0;
        let path = ObjectPath::try_from("/org/nemode/BluetoothAgent").unwrap();
        let xml = gio::DBusNodeInfo::for_xml(r#"<node><interface name="org.bluez.Agent1">
            <method name="Release"/><method name="Cancel"/>
            <method name="RequestPinCode"><arg type="o" direction="in"/><arg type="s" direction="out"/></method>
            <method name="RequestPasskey"><arg type="o" direction="in"/><arg type="u" direction="out"/></method>
            <method name="DisplayPinCode"><arg type="o"/><arg type="s"/></method>
            <method name="DisplayPasskey"><arg type="o"/><arg type="u"/><arg type="q"/></method>
            <method name="RequestConfirmation"><arg type="o"/><arg type="u"/></method>
            <method name="RequestAuthorization"><arg type="o"/></method>
            <method name="AuthorizeService"><arg type="o"/><arg type="s"/></method>
        </interface></node>"#).map_err(|error| error.to_string())?;
        let interface = xml.lookup_interface("org.bluez.Agent1").unwrap();
        let status = self.status.clone();
        let expected_device = device.clone();
        let active_dialog = std::rc::Rc::new(glib::WeakRef::<gtk::Dialog>::new());
        let pending_dialog = active_dialog.clone();
        let registration = bus
            .register_object(&path, &interface)
            .method_call(move |_, sender, _, _, method, args, invocation| {
                if sender != Some(owner.as_str()) {
                    invocation.return_dbus_error("org.bluez.Error.Rejected", "Unexpected caller");
                    return;
                }
                if matches!(method, "Release" | "Cancel") {
                    if let Some(dialog) = pending_dialog.upgrade() {
                        dialog.response(gtk::ResponseType::Cancel);
                    }
                    invocation.return_value(None);
                    return;
                }
                if args.try_child_get::<ObjectPath>(0).ok().flatten().as_ref()
                    != Some(&expected_device)
                {
                    invocation.return_dbus_error("org.bluez.Error.Rejected", "Unexpected device");
                    return;
                }
                let message = match method {
                    "DisplayPinCode" => {
                        let pin = args.child_get::<String>(1);
                        status.set_text(&format!("Enter {pin} on the Bluetooth device."));
                        invocation.return_value(None);
                        return;
                    }
                    "DisplayPasskey" => {
                        let pin = args.child_get::<u32>(1);
                        status.set_text(&format!("Enter {pin:06} on the Bluetooth device."));
                        invocation.return_value(None);
                        return;
                    }
                    "RequestPinCode" | "RequestPasskey" => {
                        "Enter the code shown by the device.".into()
                    }
                    "RequestConfirmation" => {
                        let pin = args.child_get::<u32>(1);
                        format!("Does the device show {pin:06}?")
                    }
                    "RequestAuthorization" => "Allow pairing with this device?".into(),
                    "AuthorizeService" => "Allow the device to use this Bluetooth service?".into(),
                    _ => {
                        invocation.return_dbus_error(
                            "org.bluez.Error.Rejected",
                            "Unknown pairing request",
                        );
                        return;
                    }
                };
                let dialog = gtk::Dialog::builder()
                    .title("Bluetooth pairing")
                    .transient_for(&parent)
                    .modal(true)
                    .destroy_with_parent(true)
                    .build();
                dialog.add_button("Cancel", gtk::ResponseType::Cancel);
                dialog.add_button("Confirm", gtk::ResponseType::Accept);
                let body = dialog.content_area();
                body.set_spacing(10);
                body.set_margin_top(12);
                body.set_margin_bottom(12);
                body.set_margin_start(12);
                body.set_margin_end(12);
                body.append(&super::settings_label(&message));
                let entry = gtk::Entry::new();
                if matches!(method, "RequestPinCode" | "RequestPasskey") {
                    body.append(&entry);
                }
                pending_dialog.set(Some(&dialog));
                let method = method.to_owned();
                glib::spawn_future_local(async move {
                    dialog.present();
                    let response = dialog.run_future().await;
                    dialog.close();
                    if response != gtk::ResponseType::Accept {
                        invocation
                            .return_dbus_error("org.bluez.Error.Rejected", "Pairing cancelled");
                        return;
                    }
                    match method.as_str() {
                        "RequestPinCode"
                            if !entry.text().is_empty() && entry.text().len() <= 16 =>
                        {
                            invocation.return_value(Some(&(entry.text().as_str(),).to_variant()))
                        }
                        "RequestPasskey" => match entry.text().parse::<u32>() {
                            Ok(key @ 0..=999_999) => {
                                invocation.return_value(Some(&(key,).to_variant()))
                            }
                            _ => invocation
                                .return_dbus_error("org.bluez.Error.Rejected", "Invalid passkey"),
                        },
                        "RequestPinCode" => {
                            invocation.return_dbus_error("org.bluez.Error.Rejected", "Invalid PIN")
                        }
                        _ => invocation.return_value(None),
                    }
                });
            })
            .build()
            .map_err(|error| error.to_string())?;
        let manager = "org.bluez.AgentManager1";
        let result = match call(
            bus,
            "/org/bluez",
            manager,
            "RegisterAgent",
            Some(&(path.clone(), "KeyboardDisplay").to_variant()),
        )
        .await
        {
            Ok(_) => {
                let result = call(bus, device, DEVICE, "Pair", None).await.map(|_| ());
                let _ = call(
                    bus,
                    "/org/bluez",
                    manager,
                    "UnregisterAgent",
                    Some(&(path,).to_variant()),
                )
                .await;
                result
            }
            Err(error) => Err(error),
        };
        if let Some(dialog) = active_dialog.upgrade() {
            dialog.response(gtk::ResponseType::Cancel);
        }
        let _ = bus.unregister_object(registration);
        result
    }

    fn button(&self, label: &str, operation: Operation) -> gtk::Button {
        let button = gtk::Button::with_label(label);
        button.set_valign(gtk::Align::Center);
        let view = self.weak_view();
        button.connect_clicked(move |_| {
            if let Some(view) = view() {
                view.update(Some(operation.clone()));
            }
        });
        button
    }

    fn show_devices(&self, objects: &Objects) {
        let mut adapters = 0;
        for (adapter, interfaces) in objects {
            let Some(properties) = interfaces.get(ADAPTER) else {
                continue;
            };
            adapters += 1;
            let powered = property::<bool>(properties, "Powered").unwrap_or(false);
            let name = property::<String>(properties, "Alias")
                .unwrap_or_else(|| "Bluetooth adapter".into());
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let label = super::settings_label(&name);
            label.set_hexpand(true);
            row.append(&label);
            row.append(&self.button(
                if powered { "Turn off" } else { "Turn on" },
                Operation::Power(adapter.clone(), !powered),
            ));
            if powered && !self.compact {
                row.append(&self.button("Search", Operation::Scan(adapter.clone())));
            }
            self.list.append(&row);
            if !powered {
                continue;
            }
            let mut count = 0;
            for (path, interfaces) in objects {
                let Some(device) = interfaces.get(DEVICE) else {
                    continue;
                };
                if property::<ObjectPath>(device, "Adapter").as_ref() != Some(adapter) {
                    continue;
                }
                let paired = property::<bool>(device, "Paired").unwrap_or(false);
                let connected = property::<bool>(device, "Connected").unwrap_or(false);
                if self.compact && !paired && !connected {
                    continue;
                }
                count += 1;
                let name = property::<String>(device, "Alias").unwrap_or_else(|| path.to_string());
                let state = if connected {
                    "Connected"
                } else if paired {
                    "Paired"
                } else {
                    "Available"
                };
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let label = super::settings_label(&format!("{name}\n{state}"));
                label.set_hexpand(true);
                row.append(&label);
                let (label, method) = if connected {
                    ("Disconnect", "Disconnect")
                } else if paired {
                    ("Connect", "Connect")
                } else {
                    ("Pair", "Pair")
                };
                row.append(&self.button(label, Operation::Device(path.clone(), method)));
                if paired && !self.compact {
                    row.append(
                        &self.button("Forget", Operation::Forget(adapter.clone(), path.clone())),
                    );
                }
                self.list.append(&row);
            }
            if count == 0 {
                self.list.append(&super::settings_label(if self.compact {
                    "No paired devices."
                } else {
                    "No devices. Search to find nearby devices."
                }));
            }
        }
        if adapters == 0 {
            self.list
                .append(&super::settings_label("No Bluetooth adapter found."));
        }
    }
}

fn content(compact: bool) -> (gtk::Box, View, gtk::Box) {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let controls = gtk::Box::new(gtk::Orientation::Vertical, 10);
    controls.set_vexpand(true);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let refresh = gtk::Button::with_label("Refresh");
    toolbar.append(&refresh);
    // Navigation stays available while BlueZ is scanning or connecting.
    root.append(&toolbar);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .propagate_natural_height(compact)
        .max_content_height(if compact { 220 } else { -1 })
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    controls.append(&scroll);
    root.append(&controls);
    let status = super::settings_label("");
    root.append(&status);
    let view = View {
        list,
        controls,
        status,
        compact,
    };
    let weak_view = view.weak_view();
    let weak_controls = view.controls.downgrade();
    refresh.connect_clicked(move |_| {
        if weak_controls
            .upgrade()
            .is_some_and(|controls| controls.is_sensitive())
        {
            if let Some(view) = weak_view() {
                view.update(None);
            }
        }
    });
    (root, view, toolbar)
}

pub fn settings_page() -> gtk::Box {
    let page = super::settings_page("Bluetooth");
    let (root, view, toolbar) = content(false);
    let tools = gtk::Button::with_label("Bluetooth tools");
    toolbar.append(&tools);
    let status = view.status.clone();
    tools.connect_clicked(move |_| {
        if let Err(error) = std::process::Command::new("nemo-de")
            .arg("bluetooth-tools")
            .spawn()
        {
            status.set_text(&error.to_string());
        }
    });
    page.append(&root);
    let weak_view = view.weak_view();
    page.connect_map(move |_| {
        if let Some(view) = weak_view().filter(|view| view.controls.is_sensitive()) {
            view.update(None);
        }
    });
    page
}

pub fn run_popup() {
    super::panel_popup::run(
        "org.nemode.Bluetooth",
        "nemo-bluetooth",
        "Bluetooth",
        65,
        |window| {
            let (root, view, toolbar) = content(true);
            toolbar.append(&super::panel_popup::settings_button(
                window,
                "Bluetooth Settings",
                "--bluetooth-page",
                &view.status,
            ));
            view.update(None);
            root
        },
    );
}

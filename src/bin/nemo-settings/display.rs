use gtk::{glib, prelude::*};
use nemo_de::display::{self, DisplaySettings, Mode, Output, PREVIEW_SECONDS};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

fn select(label: &str, dropdown: &gtk::DropDown) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let name = super::settings_label(label);
    name.set_hexpand(true);
    row.append(&name);
    row.append(dropdown);
    dropdown.update_property(&[gtk::accessible::Property::Label(label)]);
    row
}

fn preview(
    parent: &gtk::ApplicationWindow,
    settings: &DisplaySettings,
    finished: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    let request = serde_json::to_string(settings).map_err(|error| error.to_string())?;
    let mut process = Command::new("nemo-de")
        .args(["display-preview", &request])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut reply = String::new();
    BufReader::new(process.stdout.take().unwrap())
        .read_line(&mut reply)
        .map_err(|error| error.to_string())?;
    if reply.trim() != "ready" {
        let result = process
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        return Err(String::from_utf8_lossy(&result.stderr).trim().to_owned());
    }

    let dialog = gtk::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .text("Keep these display settings?")
        .build();
    dialog.add_button("Revert", gtk::ResponseType::Cancel);
    dialog.add_button("Keep Changes", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Cancel);
    let clock = Rc::new(Cell::new(PREVIEW_SECONDS));
    dialog.set_secondary_text(Some(&format!("Reverting in {} seconds.", clock.get())));
    let weak_dialog = dialog.downgrade();
    glib::timeout_add_local(Duration::from_secs(1), move || {
        let Some(dialog) = weak_dialog.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if !dialog.is_visible() {
            return glib::ControlFlow::Break;
        }
        clock.set(clock.get() - 1);
        if clock.get() == 0 {
            dialog.response(gtk::ResponseType::Cancel);
            return glib::ControlFlow::Break;
        }
        dialog.set_secondary_text(Some(&format!("Reverting in {} seconds.", clock.get())));
        glib::ControlFlow::Continue
    });

    let process = RefCell::new(Some(process));
    let finished = RefCell::new(Some(finished));
    dialog.connect_response(move |dialog, response| {
        let Some(mut process) = process.borrow_mut().take() else {
            return;
        };
        if let Some(mut input) = process.stdin.take() {
            if response == gtk::ResponseType::Accept {
                let _ = input.write_all(b"K");
            }
        }
        let result = process
            .wait_with_output()
            .map_err(|error| error.to_string())
            .and_then(|output| {
                if output.status.success() {
                    Ok(())
                } else {
                    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
                }
            });
        dialog.close();
        if let Some(finished) = finished.borrow_mut().take() {
            finished(result);
        }
    });
    dialog.present();
    Ok(())
}

fn rates(output: &Output, size: (u32, u32)) -> Vec<Mode> {
    let mut modes: Vec<_> = output
        .modes
        .iter()
        .copied()
        .filter(|mode| (mode.width, mode.height) == size)
        .collect();
    modes.sort_by(|a, b| b.refresh.total_cmp(&a.refresh));
    modes
}

fn set_rates(dropdown: &gtk::DropDown, modes: &[Mode]) {
    let labels: Vec<_> = modes
        .iter()
        .map(|mode| format!("{:.3} Hz", mode.refresh))
        .collect();
    dropdown.set_model(Some(&gtk::StringList::new(
        &labels.iter().map(String::as_str).collect::<Vec<_>>(),
    )));
    dropdown.set_selected(modes.iter().position(|mode| mode.current).unwrap_or(0) as u32);
}

fn show_modes(
    parent: &gtk::ApplicationWindow,
    body: &gtk::Box,
    output: Output,
    reload: gtk::Button,
    message: &gtk::Label,
) {
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
    let Some(current) = output.modes.iter().find(|mode| mode.current).copied() else {
        return;
    };
    let mut sizes: Vec<_> = output
        .modes
        .iter()
        .map(|mode| (mode.width, mode.height))
        .collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.dedup();
    let labels: Vec<_> = sizes.iter().map(|(w, h)| format!("{w} × {h}")).collect();
    let resolution =
        gtk::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    resolution.set_selected(
        sizes
            .iter()
            .position(|size| *size == (current.width, current.height))
            .unwrap() as u32,
    );
    let refresh = gtk::DropDown::from_strings(&[]);
    set_rates(&refresh, &rates(&output, (current.width, current.height)));
    let current_scale = output.scale.unwrap_or(1.0);
    let scale =
        gtk::SpinButton::with_range(0.5_f64.min(current_scale), 4.0_f64.max(current_scale), 0.25);
    scale.set_digits(2);
    scale.set_value(current_scale);
    scale.update_property(&[gtk::accessible::Property::Label("Scale")]);
    let scale_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let scale_label = super::settings_label("Scale");
    scale_label.set_hexpand(true);
    scale_row.append(&scale_label);
    scale_row.append(&scale);
    body.append(&select("Resolution", &resolution));
    body.append(&select("Refresh rate", &refresh));
    body.append(&scale_row);
    let button = gtk::Button::with_label("Apply Display Settings");
    button.add_css_class("suggested-action");
    button.set_halign(gtk::Align::End);
    body.append(&button);

    let sizes = Rc::new(sizes);
    let output = Rc::new(output);
    let mode_sizes = sizes.clone();
    let mode_output = output.clone();
    let rate_dropdown = refresh.clone();
    resolution.connect_selected_notify(move |resolution| {
        if let Some(size) = mode_sizes.get(resolution.selected() as usize) {
            set_rates(&rate_dropdown, &rates(&mode_output, *size));
        }
    });
    let weak_parent = parent.downgrade();
    let weak_message = message.downgrade();
    let weak_reload = reload.downgrade();
    button.connect_clicked(move |_| {
        let (Some(parent), Some(message), Some(reload)) = (
            weak_parent.upgrade(),
            weak_message.upgrade(),
            weak_reload.upgrade(),
        ) else {
            return;
        };
        let Some(size) = sizes.get(resolution.selected() as usize) else {
            return;
        };
        let modes = rates(&output, *size);
        let Some(mode) = modes.get(refresh.selected() as usize) else {
            return;
        };
        scale.update();
        let settings = DisplaySettings::new(&output, *mode, scale.value());
        let finished_message = message.clone();
        if let Err(error) = preview(&parent, &settings, move |result| {
            reload.emit_clicked();
            if let Err(error) = result {
                finished_message.set_text(&error);
            }
        }) {
            message.set_text(&error);
        }
    });
}

pub fn settings_page(parent: &gtk::ApplicationWindow) -> gtk::Box {
    let page = super::settings_page("Display");
    let output = gtk::DropDown::from_strings(&[]);
    page.append(&select("Display", &output));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.append(&body);
    let message = super::settings_label("");
    page.append(&message);
    let reload = gtk::Button::with_label("Refresh Displays");
    reload.set_halign(gtk::Align::Start);
    page.append(&reload);
    let outputs = Rc::new(RefCell::new(Vec::<Output>::new()));
    let mode_outputs = outputs.clone();
    let weak_parent = parent.downgrade();
    let weak_body = body.downgrade();
    let weak_message = message.downgrade();
    let weak_reload = reload.downgrade();
    output.connect_selected_notify(move |dropdown| {
        if let (Some(parent), Some(body), Some(reload), Some(message), Some(output)) = (
            weak_parent.upgrade(),
            weak_body.upgrade(),
            weak_reload.upgrade(),
            weak_message.upgrade(),
            mode_outputs
                .borrow()
                .get(dropdown.selected() as usize)
                .cloned(),
        ) {
            show_modes(&parent, &body, output, reload, &message);
        }
    });

    let weak_parent = parent.downgrade();
    reload.connect_clicked(move |reload| {
        let Some(parent) = weak_parent.upgrade() else {
            return;
        };
        let selected = outputs
            .borrow()
            .get(output.selected() as usize)
            .map(|output| output.name.clone());
        while let Some(child) = body.first_child() {
            body.remove(&child);
        }
        message.set_text("No active displays found.");
        let connected = match display::outputs() {
            Ok(connected) => connected
                .into_iter()
                .filter(|display| display.enabled && display.modes.iter().any(|mode| mode.current))
                .collect::<Vec<_>>(),
            Err(error) => {
                message.set_text(&error.to_string());
                Vec::new()
            }
        };
        let names: Vec<_> = connected
            .iter()
            .map(|display| display.description.as_str())
            .collect();
        let model = gtk::StringList::new(&names);
        let next = connected
            .iter()
            .position(|display| selected.as_ref() == Some(&display.name))
            .unwrap_or(0);
        *outputs.borrow_mut() = connected;
        output.set_model(Some(&model));
        output.set_selected(next as u32);
        if let Some(display) = outputs.borrow().get(next).cloned() {
            message.set_text("");
            show_modes(&parent, &body, display, reload.clone(), &message);
        }
    });
    page.connect_map(move |_| reload.emit_clicked());
    page
}

#[path = "nemo-launcher/calendar.rs"]
mod calendar;

use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use nemo_de::{load_config, set_pinned_app};
use std::{cell::RefCell, process::Command, rc::Rc};

fn main() {
    std::env::set_var("GSK_RENDERER", "cairo");
    if std::env::args().nth(1).as_deref() == Some("--calendar") {
        calendar::run();
        return;
    }
    let app = gtk::Application::builder()
        .application_id("org.nemode.Launcher")
        .build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.close();
            return;
        }
        let config = match load_config() {
            Ok(config) => Rc::new(RefCell::new(config)),
            Err(error) => { eprintln!("{error}"); return; }
        };
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }
        let (background, surface, text) = if config.borrow().theme == "dark" {
            ("#171d27", "#202938", "#edf2fa")
        } else {
            ("#f5f7fb", "#ffffff", "#243247")
        };
        let css = gtk::CssProvider::new();
        css.load_from_data(&format!(
            "* {{ transition: none; animation: none; }}
             window {{ background: {background}; color: {text}; border: 1px solid alpha({text}, 0.14); border-radius: 12px; }}
             label {{ color: {text}; }}
             list, list.navigation-sidebar {{ background: {surface}; color: {text}; border-radius: 10px; }}
             list.applications-list, list.applications-list > row {{ border: none; box-shadow: none; outline: none; }}
             row {{ background: transparent; color: {text}; border-radius: 7px; }}
             row:hover {{ background: alpha(#729fcf, 0.16); }}
             row:selected {{ background: #375a86; color: white; }}
             row:selected label {{ color: white; }}
             button {{ background: {surface}; color: {text}; border: 1px solid alpha({text}, 0.12); border-radius: 7px; box-shadow: none; }}
             button.flat {{ background: transparent; border-color: transparent; }}
             button:hover {{ background: alpha(#729fcf, 0.25); }}
             button.pin {{ background: transparent; border: none; color: #687383; font-size: 18px; min-width: 18px; min-height: 18px; padding: 2px 4px; }}
             button.pin:checked {{ background: transparent; color: #ffd34d; text-shadow: 0 0 5px alpha(#ffd34d, 0.7); }}
             button:checked {{ background: #375a86; color: white; }}
             searchentry {{ background: {surface}; color: {text}; border: 1px solid alpha({text}, 0.18); border-radius: 9px; padding: 5px; box-shadow: none; }}
             searchentry text {{ background: transparent; color: {text}; caret-color: {text}; }}
             searchentry image {{ color: {text}; }}
             separator {{ background: alpha({text}, 0.12); }}
             scrollbar {{ background: transparent; }}
             scrollbar slider {{ background: alpha({text}, 0.28); border-radius: 6px; }}"
        ));
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        let window = gtk::ApplicationWindow::builder().application(app)
            .title("NemoDE Applications").decorated(false).resizable(false).default_width(490).default_height(450).build();
        window.init_layer_shell();
        window.set_namespace("nemo-launcher");
        window.set_layer(Layer::Top);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Left, true);
        window.set_margin(Edge::Top, 38);
        window.set_margin(Edge::Left, 8);
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.set_size_request(466, 426);
        root.set_hexpand(false);
        root.set_vexpand(false);
        root.set_margin_top(10);
        root.set_margin_bottom(10);
        root.set_margin_start(10);
        root.set_margin_end(10);
        let search = gtk::SearchEntry::builder().placeholder_text("Search applications…").build();
        root.append(&search);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        body.set_vexpand(true);
        let categories = gtk::DropDown::from_strings(&[
            "All applications", "Pinned", "Internet", "Office", "Graphics",
            "Multimedia", "Development", "System", "Utilities", "Games",
        ]);
        let sidebar = gtk::ListBox::new();
        sidebar.set_width_request(150);
        sidebar.add_css_class("navigation-sidebar");
        for (title, icon) in [
            ("All applications", "view-grid-symbolic"),
            ("Favorites", "starred-symbolic"),
            ("Internet", "applications-internet"),
            ("Office", "applications-office"),
            ("Graphics", "applications-graphics"),
            ("Sound & Video", "applications-multimedia"),
            ("Development", "applications-development"),
            ("System", "applications-system"),
            ("Accessories", "applications-utilities"),
            ("Games", "applications-games"),
        ] {
            let item = gtk::Box::new(gtk::Orientation::Horizontal, 7);
            item.set_margin_start(7);
            item.set_margin_end(7);
            item.set_margin_top(6);
            item.set_margin_bottom(6);
            let image = gtk::Image::from_icon_name(icon);
            image.set_pixel_size(16);
            item.append(&image);
            let label = gtk::Label::new(Some(title));
            label.set_xalign(0.0);
            item.append(&label);
            sidebar.append(&item);
        }
        let selector = categories.clone();
        sidebar.connect_row_selected(move |_, row| {
            if let Some(row) = row { selector.set_selected(row.index() as u32); }
        });
        sidebar.select_row(sidebar.row_at_index(0).as_ref());

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("applications-list");
        let scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(false).propagate_natural_height(false)
            .min_content_height(350).max_content_height(350)
            .min_content_width(270).max_content_width(270).build();
        scroll.set_hexpand(true);
        body.append(&scroll);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&sidebar);
        root.append(&body);
        let error_label = gtk::Label::new(None);
        error_label.set_wrap(false);
        error_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        error_label.set_max_width_chars(55);
        error_label.set_visible(false);
        root.append(&error_label);
        let query = Rc::new(RefCell::new(String::new()));
        let selected_category = Rc::new(RefCell::new(0u32));
        let keys = ["", "", "Network", "Office", "Graphics", "AudioVideo",
                    "Development", "System", "Utility", "Game"];
        // Update shared filter state before the row callbacks run.
        let query_state = query.clone();
        search.connect_changed(move |entry| *query_state.borrow_mut() = entry.text().to_lowercase());
        let category_state = selected_category.clone();
        categories.connect_selected_notify(move |selector| {
            *category_state.borrow_mut() = selector.selected();
        });
        let mut apps = gtk::gio::AppInfo::all();
        apps.sort_by_cached_key(|app| app.display_name().to_lowercase());
        let mut seen = std::collections::HashSet::new();
        for info in apps {
            let Some(id) = info.id() else { continue };
            if !info.should_show() || !seen.insert(id.to_string()) { continue; }
            let id = id.to_string();
            let Some(desktop) = info.downcast_ref::<gtk::gio::DesktopAppInfo>().cloned()
                .or_else(|| gtk::gio::DesktopAppInfo::new(&id)) else { continue };
            let row = gtk::ListBoxRow::new();
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            content.set_margin_top(1); content.set_margin_bottom(1);
            content.set_margin_start(4); content.set_margin_end(4);
            let launch = gtk::Button::new();
            launch.add_css_class("flat"); launch.set_hexpand(true);
            let details = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let image = info.icon().map(|icon| gtk::Image::from_gicon(&icon))
                .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable"));
            image.set_pixel_size(20); details.append(&image);
            let label = gtk::Label::new(Some(&info.display_name()));
            label.set_xalign(0.0); label.set_hexpand(true);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(24);
            details.append(&label);
            launch.set_child(Some(&details));
            let error = error_label.clone(); let parent = window.clone();
            launch.connect_clicked(move |_| {
                match info.launch(&[], None::<&gtk::gio::AppLaunchContext>) {
                    Ok(()) => parent.close(),
                    Err(err) => {
                        error.set_text(&format!("Could not launch application: {err}"));
                        error.set_visible(true);
                    }
                }
            });
            let pin = gtk::ToggleButton::with_label("☆");
            pin.add_css_class("pin");
            pin.set_tooltip_text(Some("Pin to applications"));
            pin.set_active(config.borrow().pinned_apps.contains(&id));
            pin.set_label(if pin.is_active() { "★" } else { "☆" });
            let saved = config.clone(); let pin_id = id.clone(); let error = error_label.clone();
            pin.connect_toggled(move |toggle| {
                toggle.set_label(if toggle.is_active() { "★" } else { "☆" });
                let was_pinned = saved.borrow().pinned_apps.contains(&pin_id);
                if toggle.is_active() == was_pinned { return; }
                match set_pinned_app(&pin_id, toggle.is_active()) {
                    Ok(config) => *saved.borrow_mut() = config,
                    Err(err) => {
                        toggle.set_active(was_pinned);
                        error.set_text(&format!("Could not save pinned apps: {err}"));
                        error.set_visible(true);
                    }
                }
            });
            content.append(&launch); content.append(&pin); row.set_child(Some(&content));
            // Store search metadata on the row through a captured filter callback.
            let text = format!("{} {} {}", desktop.display_name(),
                desktop.description().unwrap_or_default(), id).to_lowercase();

            list.append(&row);
            let query = query.clone(); let category = selected_category.clone();
            let saved = config.clone(); let row_ref = row.downgrade();
            let categories_text = desktop.categories().unwrap_or_default().to_string();
            let update = Rc::new(move || {
                if let Some(row) = row_ref.upgrade() {
                    let category = *category.borrow() as usize;
                    let category_matches = match category {
                        0 => true,
                        1 => saved.borrow().pinned_apps.contains(&id),
                        index => categories_text.split(';').any(|value| value == keys[index]),
                    };
                    row.set_visible(category_matches && query.borrow().split_whitespace().all(|term| text.contains(term)));
                }
            });
            let update_search = update.clone();
            search.connect_changed(move |_| update_search());
            categories.connect_selected_notify(move |_| update());
        }
        let confirmation = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let bottom = gtk::Stack::new();
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bottom.add_named(&footer, Some("controls"));
        bottom.add_named(&confirmation, Some("confirmation"));
        bottom.set_visible_child_name("controls");
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        actions.set_visible(false);
        footer.append(&actions);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        footer.append(&spacer);
        let settings = gtk::Button::from_icon_name("preferences-system-symbolic");
        settings.set_tooltip_text(Some("Settings"));
        let parent = window.clone();
        settings.connect_clicked(move |_| {
            if Command::new("nemo-settings").spawn().is_ok() { parent.close(); }
        });
        footer.append(&settings);
        let power = gtk::ToggleButton::new();
        power.set_icon_name("system-shutdown-symbolic");
        power.set_tooltip_text(Some("Session"));
        footer.append(&power);
        let action_panel = actions.clone();
        power.connect_toggled(move |button| action_panel.set_visible(button.is_active()));
        let power_manager = if std::path::Path::new("/usr/bin/systemctl").exists() {
            "systemctl"
        } else {
            "loginctl"
        };
        for (label, icon, program, args) in [
            ("Lock", "system-lock-screen-symbolic", "nemo-de", vec!["lock"]),
            ("Log Out", "system-log-out-symbolic", "labwc", vec!["--exit"]),
            ("Sleep", "weather-clear-night-symbolic", "nemo-de", vec!["suspend"]),
            ("Restart", "system-reboot-symbolic", power_manager, vec!["reboot"]),
            ("Power Off", "system-shutdown-symbolic", power_manager, vec!["poweroff"]),
        ] {
            let button = gtk::Button::from_icon_name(icon);
            button.set_tooltip_text(Some(label));
            button.update_property(&[gtk::accessible::Property::Label(label)]);
            button.set_size_request(38, 34);
            let parent = window.clone(); let error = error_label.clone();
            let confirmation = confirmation.downgrade();
            let bottom = bottom.downgrade();
            button.connect_clicked(move |action| {
                let (Some(confirmation), Some(bottom)) = (confirmation.upgrade(), bottom.upgrade()) else {
                    return;
                };
                while let Some(child) = confirmation.first_child() {
                    confirmation.remove(&child);
                }
                let question = gtk::Label::new(Some(&format!("{label}?")));
                question.set_hexpand(true);
                question.set_xalign(0.0);
                let cancel = gtk::Button::with_label("Cancel");
                let accept = gtk::Button::with_label(label);
                accept.add_css_class("destructive-action");
                confirmation.append(&question);
                confirmation.append(&cancel);
                confirmation.append(&accept);
                bottom.set_visible_child_name("confirmation");
                let controls = bottom.downgrade();
                let action = action.downgrade();
                cancel.connect_clicked(move |_| {
                    if let Some(controls) = controls.upgrade() {
                        controls.set_visible_child_name("controls");
                    }
                    if let Some(action) = action.upgrade() {
                        action.grab_focus();
                    }
                });
                let error = error.clone(); let parent = parent.clone(); let args = args.clone();
                accept.connect_clicked(move |_| {
                        let mut command = Command::new(program);
                        command.args(&args);
                        if program == "labwc" && std::env::var_os("LABWC_PID").is_none() {
                            if let Ok(output) = Command::new("pgrep").args(["-u", &std::env::var("USER").unwrap_or_default(), "-x", "labwc"]).output() {
                                let pids = String::from_utf8_lossy(&output.stdout);
                                if pids.split_whitespace().count() == 1 {
                                    command.env("LABWC_PID", pids.trim());
                                }
                            }
                        }
                        let message = match command.output() {
                            Ok(output) if output.status.success() => {
                                parent.close();
                                return;
                            }
                            Ok(output) => format!("Could not {label}: {}",
                                String::from_utf8_lossy(&output.stderr).trim()),
                            Err(err) => format!("Could not {label}: {err}"),
                        };
                        error.set_text(&message);
                        error.set_visible(true);
                });
                cancel.grab_focus();
            });
            actions.append(&button);
        }
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&bottom);

        let escape = gtk::EventControllerKey::new();
        // Handle Escape before the focused SearchEntry consumes it as stop-search.
        escape.set_propagation_phase(gtk::PropagationPhase::Capture);
        let parent = window.clone();
        escape.connect_key_pressed(move |_, key, _, _| {
            if key != gtk::gdk::Key::Escape {
                return gtk::glib::Propagation::Proceed;
            }
            if bottom.visible_child_name().as_deref() == Some("confirmation") {
                bottom.set_visible_child_name("controls");
                power.grab_focus();
            } else {
                parent.close();
            }
            gtk::glib::Propagation::Stop
        });
        window.add_controller(escape);
        let armed = Rc::new(std::cell::Cell::new(false));
        let armed_notify = armed.clone();
        let pending = Rc::new(std::cell::Cell::new(false));
        let pending_notify = pending.clone();
        window.connect_is_active_notify(move |window| {
            if window.is_active() {
                armed_notify.set(true);
                return;
            }
            if !armed_notify.get() || pending_notify.replace(true) { return; }
            let window = window.downgrade();
            let pending = pending_notify.clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
                pending.set(false);
                if let Some(window) = window.upgrade() {
                    let dialog_active = window.application().is_some_and(|app| {
                        app.windows().iter().any(|child| child.is_active()
                            && child.transient_for().as_ref() == Some(&window.clone().upcast()))
                    });
                    if !window.is_active() && !dialog_active { window.close(); }
                }
            });
        });
        window.set_child(Some(&root)); window.present(); search.grab_focus();
    });
    app.run_with_args(&[] as &[&str]);
}

#[path = "nemo-settings/display.rs"]
mod display;
#[path = "nemo-settings/shortcuts.rs"]
mod shortcuts;
#[path = "nemo-settings/bluetooth.rs"]
mod bluetooth;
#[path = "nemo-settings/panel_popup.rs"]
mod panel_popup;
#[path = "nemo-settings/network.rs"]
mod network;
use gtk::prelude::*;
use nemo_de::{apply_settings, load_config, reload_appearance, validate_config, Config};

fn settings_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

fn settings_page(title: &str) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_margin_top(22);
    page.set_margin_bottom(22);
    let heading = settings_label(title);
    heading.add_css_class("title-1");
    page.append(&heading);
    page
}

fn installed_themes(kind: &str, defaults: &[&str]) -> Vec<String> {
    let mut names: std::collections::BTreeSet<String> =
        defaults.iter().map(|name| name.to_string()).collect();
    let home = gtk::glib::home_dir();
    let directory = if kind == "gtk" { "themes" } else { "icons" };
    let roots = [
        gtk::glib::user_data_dir().join(directory),
        home.join(format!(".{directory}")),
        std::path::PathBuf::from("/usr/local/share").join(directory),
        std::path::PathBuf::from("/usr/share").join(directory),
    ];
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let valid = match kind {
                "gtk" => {
                    path.join("gtk-4.0/gtk.css").exists() || path.join("gtk-3.0/gtk.css").exists()
                }
                "cursor" => path.join("cursors").is_dir(),
                _ => path.join("index.theme").exists() && !path.join("cursors").is_dir(),
            };
            if valid {
                names.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    names.into_iter().collect()
}

fn theme_selector(names: &[String], current: &str) -> gtk::DropDown {
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let selector = gtk::DropDown::from_strings(&labels);
    selector.set_selected(names.iter().position(|name| name == current).unwrap_or(0) as u32);
    selector
}

fn settings_sidebar(stack: &gtk::Stack) -> gtk::ListBox {
    let sidebar = gtk::ListBox::new();
    sidebar.add_css_class("navigation-sidebar");
    sidebar.set_selection_mode(gtk::SelectionMode::Browse);
    sidebar.set_width_request(185);
    sidebar.update_property(&[gtk::accessible::Property::Label("Settings sections")]);
    let pages = stack.pages();
    for index in 0..pages.n_items() {
        let Some(page) = pages.item(index).and_downcast::<gtk::StackPage>() else { continue };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.set_margin_top(9);
        row.set_margin_bottom(9);
        row.set_margin_start(12);
        row.set_margin_end(12);
        if let Some(name) = page.icon_name() {
            let icon = gtk::Image::from_icon_name(&name);
            icon.set_pixel_size(16);
            row.append(&icon);
        }
        let label = gtk::Label::new(page.title().as_deref());
        label.set_xalign(0.0);
        row.append(&label);
        sidebar.append(&row);
    }
    let initial = sidebar.row_at_index(0);
    sidebar.select_row(initial.as_ref());

    let weak_stack = stack.downgrade();
    sidebar.connect_row_selected(move |_, row| {
        let (Some(stack), Some(row)) = (weak_stack.upgrade(), row) else { return };
        if let Some(page) = stack.pages().item(row.index() as u32).and_downcast::<gtk::StackPage>() {
            let child = page.child();
            if stack.visible_child().as_ref() != Some(&child) {
                stack.set_visible_child(&child);
            }
        }
    });
    let weak_sidebar = sidebar.downgrade();
    stack.connect_visible_child_notify(move |stack| {
        let (Some(sidebar), Some(child)) = (weak_sidebar.upgrade(), stack.visible_child()) else { return };
        let pages = stack.pages();
        for index in 0..pages.n_items() {
            let Some(page) = pages.item(index).and_downcast::<gtk::StackPage>() else { continue };
            if page.child() == child {
                sidebar.select_row(sidebar.row_at_index(index as i32).as_ref());
                break;
            }
        }
    });
    sidebar
}

fn settings(page: Option<&str>) {
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    let app = gtk::Application::builder()
        .application_id("org.nemode.Settings")
        .flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_command_line(|app, command| {
        app.activate();
        if let Some(page) = command.arguments().get(1).and_then(|arg| arg.to_str()).filter(|page| matches!(*page, "network" | "bluetooth")) {
            app.activate_action(&format!("show-{page}"), None);
        }
        0
    });
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        let config = match load_config() {
            Ok(config) => config,
            Err(error) => {
                let dialog = gtk::MessageDialog::builder()
                    .application(app)
                    .message_type(gtk::MessageType::Error)
                    .buttons(gtk::ButtonsType::Close)
                    .text("Could not read NemoDE settings")
                    .secondary_text(error.to_string())
                    .build();
                dialog.connect_response(|dialog, _| dialog.close());
                dialog.present();
                return;
            }
        };
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_theme_name(Some(&config.gtk_theme));
            settings.set_gtk_application_prefer_dark_theme(config.theme == "dark");
            settings.set_gtk_icon_theme_name(Some(&config.icon_theme));
        }
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("NemoDE Settings")
            .default_width(820)
            .default_height(540)
            .build();
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 14);
        box_.set_margin_top(22);
        box_.set_margin_bottom(22);
        box_.set_margin_start(22);
        box_.set_margin_end(22);
        let heading = gtk::Label::new(Some("Appearance"));
        heading.add_css_class("title-1");
        heading.set_halign(gtk::Align::Start);

        let theme = gtk::DropDown::from_strings(&["Light", "Dark"]);
        theme.set_selected(if config.theme == "dark" { 1 } else { 0 });
        let gtk_names = installed_themes("gtk", &["Adwaita", "Adwaita-dark"]);
        let gtk_selector = theme_selector(&gtk_names, &config.gtk_theme);
        let cursor_names = installed_themes("cursor", &["Adwaita", "NemoDE-cursors"]);
        let cursor_selector = theme_selector(&cursor_names, &config.cursor_theme);
        let icon_names = installed_themes("icons", &["Adwaita", "Papirus"]);
        let icon_selector = theme_selector(&icon_names, &config.icon_theme);
        let wallpaper_label = gtk::Label::new(Some("Desktop wallpaper"));
        wallpaper_label.set_halign(gtk::Align::Start);
        let wallpaper = gtk::Entry::new();
        wallpaper.set_placeholder_text(Some("Image path (leave blank for a solid color)"));
        wallpaper.set_text(&config.wallpaper);
        let browse = gtk::Button::with_label("Choose Image…");
        let wallpaper_for_dialog = wallpaper.clone();
        let parent = window.clone();
        browse.connect_clicked(move |_| {
            let dialog = gtk::FileChooserNative::new(
                Some("Choose Wallpaper"),
                Some(&parent),
                gtk::FileChooserAction::Open,
                Some("Choose"),
                Some("Cancel"),
            );
            let entry = wallpaper_for_dialog.clone();
            dialog.connect_response(move |d, response| {
                if response == gtk::ResponseType::Accept {
                    if let Some(file) = d.file().and_then(|f| f.path()) {
                        entry.set_text(&file.to_string_lossy());
                    }
                }
            });
            dialog.show();
        });
        let pages = gtk::Stack::new();
        pages.set_hexpand(true);
        pages.set_vexpand(true);
        pages.add_titled(&box_, Some("appearance"), "Appearance")
            .set_icon_name("preferences-desktop-appearance-symbolic");

        let keyboard = settings_page("Keyboard & Input");
        let natural_scroll = gtk::CheckButton::with_label("Natural scrolling on the touchpad");
        natural_scroll.set_active(config.touchpad_natural_scroll);
        keyboard.append(&natural_scroll);
        keyboard.append(&settings_label("When enabled, content follows your fingers."));
        keyboard.append(&settings_label("Keyboard layouts"));
        let layout_list = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let mut layout_choices = Vec::new();
        let available = [
            ("us", "English (US)"), ("gb", "English (UK)"),
            ("ru", "Russian"), ("ua", "Ukrainian"), ("de", "German"),
            ("fr", "French"), ("es", "Spanish"), ("pl", "Polish"),
            ("it", "Italian"), ("pt", "Portuguese"), ("cz", "Czech"),
            ("tr", "Turkish"), ("jp", "Japanese"),
        ];
        let mut layouts: Vec<(String, String)> = available.iter()
            .map(|(code, name)| (code.to_string(), name.to_string())).collect();
        for code in config.keyboard_layout.split(',').filter(|code| !code.is_empty()) {
            if !layouts.iter().any(|(known, _)| known == code) {
                layouts.push((code.to_string(), code.to_string()));
            }
        }
        for (code, title) in layouts {
            let toggle = gtk::CheckButton::with_label(&title);
            toggle.set_active(config.keyboard_layout.split(',').any(|saved| saved == code));
            layout_list.append(&toggle);
            layout_choices.push((code, toggle));
        }
        let layout_scroll = gtk::ScrolledWindow::builder().child(&layout_list)
            .min_content_height(130).max_content_height(130)
            .hscrollbar_policy(gtk::PolicyType::Never).build();
        keyboard.append(&layout_scroll);
        keyboard.append(&settings_label("Select up to four layouts. Alt+Shift switches layouts. No selection uses the system default."));
        let shortcut_values = shortcuts::add_rows(&window, &keyboard, &config);
        let keyboard_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&keyboard)
            .build();
        pages.add_titled(&keyboard_scroll, Some("input"), "Keyboard & Input")
            .set_icon_name("input-keyboard-symbolic");

        let programs = settings_page("Applications");
        programs.append(&settings_label("Choose the applications used to open links and files."));
        let roles: [(&str, &[&str]); 6] = [
            ("Web browser", &["x-scheme-handler/http", "x-scheme-handler/https", "text/html"]),
            ("Terminal", &[]),
            ("File manager", &["inode/directory"]),
            ("Music player", &["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-wav"]),
            ("Image viewer", &["image/jpeg", "image/png", "image/webp", "image/gif"]),
            ("Text editor", &["text/plain"]),
        ];
        let mut choices = Vec::new();
        for (name, types) in roles {
            let mut apps = if types.is_empty() {
                gtk::gio::AppInfo::all().into_iter().filter(|app| {
                    app.id().and_then(|id| gtk::gio::DesktopAppInfo::new(&id))
                        .and_then(|desktop| desktop.categories())
                        .is_some_and(|categories| categories.split(';').any(|c| c == "TerminalEmulator"))
                }).collect::<Vec<_>>()
            } else {
                types.iter().flat_map(|mime| gtk::gio::AppInfo::all_for_type(mime))
                    .collect::<Vec<_>>()
            };
            apps.sort_by_key(|app| app.display_name().to_lowercase());
            let mut seen = std::collections::HashSet::new();
            apps.retain(|app| app.id().is_some_and(|id| seen.insert(id.to_string())));
            let current = if types.is_empty() {
                Some(config.default_terminal.clone())
            } else {
                gtk::gio::AppInfo::default_for_type(types[0], false)
                    .and_then(|app| app.id()).map(|id| id.to_string())
            };
            let names: Vec<String> = apps.iter().map(|app| app.display_name().to_string()).collect();
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let selector = gtk::DropDown::from_strings(&labels);
            if let Some(index) = apps.iter().position(|app| app.id().as_deref() == current.as_deref()) {
                selector.set_selected(index as u32);
            } else {
                selector.set_selected(gtk::INVALID_LIST_POSITION);
            }
            selector.set_sensitive(!apps.is_empty());
            selector.set_hexpand(true);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
            let label = settings_label(name);
            label.set_width_chars(16);
            row.append(&label);
            row.append(&selector);
            programs.append(&row);
            if apps.is_empty() {
                programs.append(&settings_label("No compatible application is installed."));
            }
            choices.push((types, apps, selector));
        }
        pages.add_titled(&programs, Some("programs"), "Applications")
            .set_icon_name("view-app-grid-symbolic");

        pages.add_titled(&network::settings_page(), Some("network"), "Network")
            .set_icon_name("network-wireless-symbolic");
        pages.add_titled(&bluetooth::settings_page(), Some("bluetooth"), "Bluetooth")
            .set_icon_name("bluetooth-symbolic");
        for page in ["network", "bluetooth"] {
            let action = gtk::gio::SimpleAction::new(&format!("show-{page}"), None);
            let weak_pages = pages.downgrade();
            action.connect_activate(move |_, _| {
                if let Some(pages) = weak_pages.upgrade() {
                    pages.set_visible_child_name(page);
                }
            });
            app.add_action(&action);
        }

        pages.add_titled(&display::settings_page(&window), Some("display"), "Display")
            .set_icon_name("video-display-symbolic");

        let about = settings_page("About");
        about.append(&settings_label(concat!("NemoDE ", env!("CARGO_PKG_VERSION"))));
        about.append(&settings_label(&gtk::glib::os_info("PRETTY_NAME")
            .map(|name| name.to_string()).unwrap_or_else(|| "Linux".into())));
        about.append(&settings_label(&format!("Architecture: {}", std::env::consts::ARCH)));
        about.append(&settings_label("Desktop session: Wayland · labwc"));
        pages.add_titled(&about, Some("about"), "About")
            .set_icon_name("dialog-information-symbolic");

        let sidebar = settings_sidebar(&pages);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&sidebar);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&pages);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&body);
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        footer.set_margin_top(10);
        footer.set_margin_bottom(10);
        footer.set_margin_start(16);
        footer.set_margin_end(16);
        let status = settings_label("");
        status.set_hexpand(true);
        status.set_wrap(true);
        status.set_halign(gtk::Align::Start);
        let save = gtk::Button::with_label("Save Settings");
        save.add_css_class("suggested-action");
        save.set_halign(gtk::Align::End);
        let theme_for_save = theme.clone();
        let wallpaper_for_save = wallpaper.clone();
        let status_for_save = status.clone();
        let gtk_for_save = gtk_selector.clone();
        let cursor_for_save = cursor_selector.clone();
        let icon_for_save = icon_selector.clone();
        save.connect_clicked(move |_| {
            let current = match load_config() {
                Ok(config) => config,
                Err(error) => {
                    status_for_save.set_text(&error.to_string());
                    return;
                }
            };
            let selected_layouts: Vec<String> = layout_choices.iter()
                .filter(|(_, toggle)| toggle.is_active()).map(|(code, _)| code.clone()).collect();
            if selected_layouts.len() > 4 {
                status_for_save.set_text("Select no more than four keyboard layouts.");
                return;
            }
            if selected_layouts == ["ru"] {
                status_for_save.set_text("Russian is the only layout selected. Add English to type commands and passwords using Latin characters.");
                return;
            }
            let mut next = Config {
                theme: if theme_for_save.selected() == 1 {
                    "dark"
                } else {
                    "light"
                }
                .into(),
                wallpaper: wallpaper_for_save.text().to_string(),
                gtk_theme: gtk_names[gtk_for_save.selected() as usize].clone(),
                icon_theme: icon_names[icon_for_save.selected() as usize].clone(),
                cursor_theme: cursor_names[cursor_for_save.selected() as usize].clone(),
                keyboard_layout: selected_layouts.join(","),
                touchpad_natural_scroll: natural_scroll.is_active(),
                ..current
            };
            shortcut_values.save_into(&mut next);
            if let Err(error) = validate_config(&next) {
                status_for_save.set_text(&error.to_string());
                return;
            }
            for (types, apps, selector) in &choices {
                let Some(app) = apps.get(selector.selected() as usize) else { continue };
                if types.is_empty() {
                    if let Some(id) = app.id() { next.default_terminal = id.to_string(); }
                } else {
                    for mime in *types {
                        if let Err(error) = app.set_as_default_for_type(mime) {
                            status_for_save.set_text(&format!("Could not set default application: {error}"));
                            return;
                        }
                    }
                }
            }
            if let Err(error) = apply_settings(&mut next) {
                status_for_save.set_text(&format!("Could not apply settings: {error}"));
                return;
            }
            if let Some(settings) = gtk::Settings::default() {
                settings.set_gtk_theme_name(Some(&next.gtk_theme));
                settings.set_gtk_icon_theme_name(Some(&next.icon_theme));
                settings.set_gtk_application_prefer_dark_theme(next.theme == "dark");
            }
            match reload_appearance() {
                Ok(()) => status_for_save.set_text(
                    "Settings saved. Reopen apps or sign in again to refresh their appearance.",
                ),
                Err(error) => status_for_save.set_text(&format!(
                    "Settings saved. Sign in again to apply them. Live reload failed: {error}"
                )),
            }
        });
        box_.append(&heading);
        box_.append(&settings_label("Fallback color scheme"));
        box_.append(&theme);
        box_.append(&settings_label("Application theme"));
        box_.append(&gtk_selector);
        box_.append(&settings_label("Cursor theme"));
        box_.append(&cursor_selector);
        box_.append(&settings_label("Icon theme"));
        box_.append(&icon_selector);
        box_.append(&wallpaper_label);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        wallpaper.set_hexpand(true);
        row.append(&wallpaper);
        row.append(&browse);
        box_.append(&row);
        footer.append(&status);
        footer.append(&save);
        root.append(&footer);
        window.set_child(Some(&root));
        window.present();
    });
    if let Some(page) = page {
        app.run_with_args(&["nemo-settings", page]);
    } else {
        app.run_with_args(&["nemo-settings"]);
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--network") => network::run_popup(),
        Some("--network-page") => settings(Some("network")),
        Some("--bluetooth") => bluetooth::run_popup(),
        Some("--bluetooth-page") => settings(Some("bluetooth")),
        _ => settings(None),
    }
}

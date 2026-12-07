use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

pub fn run() {
    let app = gtk::Application::new(Some("org.nemode.Calendar"), Default::default());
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
        }

        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Clock and Calendar")
            .decorated(false)
            .build();
        window.init_layer_shell();
        window.set_namespace("nemo-calendar");
        window.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.add_css_class("nemo-calendar-surface");

        let (background, foreground, border) = if dark {
            ("#292a2d", "#eeeeef", "#55565a")
        } else {
            ("#fafafa", "#242426", "#d5d5d8")
        };
        let css = gtk::CssProvider::new();
        css.load_from_data(&format!(
            "window.nemo-calendar-surface {{ background: transparent; box-shadow: none; }}
             .nemo-calendar-card {{
                 padding: 12px 16px; border: 1px solid {border}; border-radius: 12px;
                 background-color: {background}; color: {foreground};
             }}
             .nemo-calendar-card calendar {{ color: {foreground}; }}"
        ));
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        let surface = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.add_css_class("nemo-calendar-card");
        content.set_halign(gtk::Align::Center);
        content.set_valign(gtk::Align::Start);
        content.set_margin_top(38);
        surface.append(&content);

        let time = gtk::Label::new(None);
        time.add_css_class("title-1");
        let date = gtk::Label::new(None);
        let calendar = gtk::Calendar::new();
        calendar.set_show_heading(true);
        calendar.set_show_day_names(true);

        update_clock(&time, &date);
        let weak_time = time.downgrade();
        let weak_date = date.downgrade();
        gtk::glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
            let (Some(time), Some(date)) = (weak_time.upgrade(), weak_date.upgrade()) else {
                return gtk::glib::ControlFlow::Break;
            };
            update_clock(&time, &date);
            gtk::glib::ControlFlow::Continue
        });

        content.append(&time);
        content.append(&date);
        content.append(&calendar);
        let outside = gtk::GestureClick::new();
        outside.set_button(0);
        outside.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak_surface = surface.downgrade();
        let weak_content = content.downgrade();
        let weak_window = window.downgrade();
        outside.connect_pressed(move |gesture, _, x, y| {
            let (Some(surface), Some(content), Some(window)) = (
                weak_surface.upgrade(),
                weak_content.upgrade(),
                weak_window.upgrade(),
            ) else {
                return;
            };
            if surface
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|widget| widget == content || widget.is_ancestor(&content))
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
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
        window.add_controller(keys);
        window.present();
        calendar.grab_focus();
    });
    app.run_with_args(&[] as &[&str]);
}

fn update_clock(time: &gtk::Label, date: &gtk::Label) {
    if let Ok(now) = gtk::glib::DateTime::now_local() {
        if let Ok(value) = now.format("%X") {
            time.set_text(&value);
        }
        if let Ok(value) = now.format("%A, %x") {
            if date.text() != value {
                date.set_text(&value);
            }
        }
    }
}

use gtk::{glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

pub fn settings_button(
    window: &gtk::ApplicationWindow,
    label: &str,
    argument: &'static str,
    status: &gtk::Label,
) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    let weak_window = window.downgrade();
    let status = status.clone();
    button.connect_clicked(move |_| {
        match std::process::Command::new("nemo-settings")
            .arg(argument)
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
    button
}

pub fn run(
    id: &str,
    namespace: &'static str,
    title: &'static str,
    offset: i32,
    build: impl Fn(&gtk::ApplicationWindow) -> gtk::Box + 'static,
) {
    let app = gtk::Application::new(Some(id), Default::default());
    app.connect_activate(move |app| {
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
            .title(title)
            .decorated(false)
            .build();
        window.init_layer_shell();
        window.set_namespace(namespace);
        window.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.add_css_class("nemo-panel-surface");
        let (background, foreground, border) = if dark {
            ("#292a2d", "#eeeeef", "#55565a")
        } else {
            ("#fafafa", "#242426", "#d5d5d8")
        };
        let css = gtk::CssProvider::new();
        css.load_from_data(&format!(
            "window.nemo-panel-surface {{ background: transparent; box-shadow: none; }}
             .nemo-panel-card {{ padding: 12px; border: 1px solid {border};
                 border-radius: 12px; background-color: {background}; color: {foreground}; }}"
        ));
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let surface = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("nemo-panel-card");
        card.set_halign(gtk::Align::End);
        card.set_valign(gtk::Align::Start);
        card.set_margin_top(38);
        card.set_margin_end(offset);
        card.set_width_request(330);
        let title = super::settings_label(title);
        title.add_css_class("title-3");
        card.append(&title);
        card.append(&build(&window));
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
    });
    app.run_with_args(&[] as &[&str]);
}

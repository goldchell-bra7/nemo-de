use gtk::{gdk, glib, prelude::*};
use std::{cell::RefCell, rc::Rc};

const MODIFIERS: [(gdk::ModifierType, &str); 6] = [
    (gdk::ModifierType::SUPER_MASK, "W"),
    (gdk::ModifierType::CONTROL_MASK, "C"),
    (gdk::ModifierType::ALT_MASK, "A"),
    (gdk::ModifierType::SHIFT_MASK, "S"),
    (gdk::ModifierType::META_MASK, "M"),
    (gdk::ModifierType::HYPER_MASK, "H"),
];

fn labwc_key(key: gdk::Key, state: gdk::ModifierType) -> Option<String> {
    let name = key.to_lower().name()?;
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let mut binding = String::new();
    for (modifier, prefix) in MODIFIERS {
        if state.contains(modifier) {
            binding.push_str(prefix);
            binding.push('-');
        }
    }
    binding.push_str(&name);
    Some(binding)
}

fn label(binding: &str) -> String {
    let mut parts = binding.split('-');
    let Some(name) = parts.next_back() else {
        return binding.into();
    };
    let Some(key) = gdk::Key::from_name(name) else {
        return binding.into();
    };
    let mut flags = gdk::ModifierType::empty();
    for part in parts {
        let Some((modifier, _)) = MODIFIERS.iter().find(|(_, prefix)| *prefix == part) else {
            return binding.into();
        };
        flags |= *modifier;
    }
    gtk::accelerator_get_label(key, flags).to_string()
}

pub fn button(
    parent: &gtk::ApplicationWindow,
    action: &str,
    initial: &str,
) -> (gtk::Button, Rc<RefCell<String>>) {
    let button = gtk::Button::with_label(&label(initial));
    button.set_tooltip_text(Some("Change shortcut"));
    let value = Rc::new(RefCell::new(initial.to_owned()));
    let pending = value.clone();
    let parent = parent.downgrade();
    let action = action.to_owned();
    button.connect_clicked(move |button| {
        let Some(parent) = parent.upgrade() else {
            return;
        };
        let dialog = gtk::Dialog::builder()
            .title("NemoDE Shortcut Recorder")
            .transient_for(&parent)
            .modal(true)
            .destroy_with_parent(true)
            .build();
        dialog.set_application(parent.application().as_ref());
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.connect_response(|dialog, _| dialog.close());
        let body = dialog.content_area();
        body.set_margin_top(16);
        body.set_margin_bottom(16);
        body.set_margin_start(16);
        body.set_margin_end(16);
        let hint = super::settings_label("Press the new shortcut. Press Esc to cancel.");
        body.append(&super::settings_label(&format!("Shortcut for {action}")));
        body.append(&hint);

        dialog.connect_map(|dialog| {
            if let Some(surface) = dialog.surface().and_downcast::<gdk::Toplevel>() {
                surface.inhibit_system_shortcuts(None::<&gdk::Event>);
            }
        });
        dialog.connect_unmap(|dialog| {
            if let Some(surface) = dialog.surface().and_downcast::<gdk::Toplevel>() {
                surface.restore_system_shortcuts();
            }
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak_dialog = dialog.downgrade();
        let weak_button = button.downgrade();
        let pending = pending.clone();
        keys.connect_key_pressed(move |controller, key, keycode, state| {
            let Some(dialog) = weak_dialog.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let modifiers = MODIFIERS
                .iter()
                .fold(gdk::ModifierType::empty(), |all, (modifier, _)| {
                    all | *modifier
                });
            if key == gdk::Key::Escape && !state.intersects(modifiers) {
                dialog.close();
                return glib::Propagation::Stop;
            }
            if let Some(event) = controller
                .current_event()
                .and_then(|event| event.downcast::<gdk::KeyEvent>().ok())
            {
                if event.is_modifier() {
                    return glib::Propagation::Stop;
                }
                // Use the base symbol for Shift+digit, Shift+punctuation and letters.
                let key = event
                    .display()
                    .and_then(|display| {
                        display
                            .translate_key(
                                keycode,
                                gdk::ModifierType::empty(),
                                event.layout() as i32,
                            )
                            .map(|(base, _, _, _)| base)
                    })
                    .unwrap_or(key);
                if let Some(binding) = labwc_key(key, state) {
                    if let Some(button) = weak_button.upgrade() {
                        button.set_label(&label(&binding));
                    }
                    *pending.borrow_mut() = binding;
                    dialog.close();
                } else {
                    hint.set_text("This key cannot be used. Try another key or press Esc.");
                }
            }
            glib::Propagation::Stop
        });
        dialog.add_controller(keys);
        dialog.present();
    });
    (button, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_named_keys_and_explicit_modifiers() {
        assert_eq!(
            labwc_key(
                gdk::Key::E,
                gdk::ModifierType::SUPER_MASK | gdk::ModifierType::LOCK_MASK
            )
            .as_deref(),
            Some("W-e")
        );
        assert_eq!(
            labwc_key(
                gdk::Key::Page_Up,
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK
            )
            .as_deref(),
            Some("C-S-Page_Up")
        );
    }
}

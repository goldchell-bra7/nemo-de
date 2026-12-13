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
    if binding.is_empty() {
        return "Not assigned".into();
    }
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

pub struct ShortcutRow {
    pub action: &'static str,
    pub value: RefCell<String>,
    title: &'static str,
    default: &'static str,
    button: glib::WeakRef<gtk::Button>,
}

impl ShortcutRow {
    fn set(&self, binding: String) {
        if let Some(button) = self.button.upgrade() {
            button.set_label(&label(&binding));
        }
        *self.value.borrow_mut() = binding;
    }
}

fn normalized(binding: &str) -> (Vec<String>, String) {
    let mut parts = binding.split('-');
    let key = parts.next_back().unwrap_or_default().to_ascii_lowercase();
    let mut modifiers: Vec<_> = parts
        .map(|part| match part.to_ascii_uppercase().as_str() {
            "MOD1" => "A".to_owned(),
            "MOD3" => "H".to_owned(),
            "MOD4" => "W".to_owned(),
            "MOD5" => "M".to_owned(),
            other => other.to_owned(),
        })
        .collect();
    modifiers.sort_unstable();
    modifiers.dedup();
    (modifiers, key)
}

pub fn add_rows(
    parent: &gtk::ApplicationWindow,
    page: &gtk::Box,
    config: &nemo_de::Config,
) -> Rc<Vec<ShortcutRow>> {
    let widgets: Vec<_> = nemo_de::SHORTCUTS
        .iter()
        .map(|&(action, title, default, _)| {
            let initial = config.shortcuts.get(action).map_or(default, String::as_str);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let heading = super::settings_label(title);
            heading.set_hexpand(true);
            let button = gtk::Button::with_label(&label(initial));
            button.set_tooltip_text(Some("Change shortcut"));
            row.append(&heading);
            row.append(&button);
            page.append(&row);
            (
                button.clone(),
                ShortcutRow {
                    action,
                    title,
                    default,
                    value: RefCell::new(initial.to_owned()),
                    button: button.downgrade(),
                },
            )
        })
        .collect();
    let (buttons, rows): (Vec<_>, Vec<_>) = widgets.into_iter().unzip();
    let rows = Rc::new(rows);
    for (index, button) in buttons.iter().enumerate() {
        connect_recorder(parent, button, rows.clone(), index);
    }
    rows
}

fn connect_recorder(
    parent: &gtk::ApplicationWindow,
    button: &gtk::Button,
    rows: Rc<Vec<ShortcutRow>>,
    index: usize,
) {
    let parent = parent.downgrade();
    button.connect_clicked(move |_| {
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
        let clear = dialog.add_button("Clear", gtk::ResponseType::Reject);
        clear.set_sensitive(!rows[index].value.borrow().is_empty());
        let reset = dialog.add_button("Restore Default", gtk::ResponseType::Other(1));
        let reassign = dialog.add_button("Reassign", gtk::ResponseType::Accept);
        reassign.set_visible(false);
        dialog.set_default_response(gtk::ResponseType::Cancel);
        let conflict = Rc::new(RefCell::new(None::<(String, Vec<usize>)>));
        let body = dialog.content_area();
        body.set_margin_top(16);
        body.set_margin_bottom(16);
        body.set_margin_start(16);
        body.set_margin_end(16);
        let hint = super::settings_label("Press the new shortcut. Press Esc to cancel.");
        body.append(&super::settings_label(&format!(
            "Shortcut for {}",
            rows[index].title
        )));
        body.append(&hint);

        let propose = {
            let rows = rows.clone();
            let conflict = conflict.clone();
            let hint = hint.clone();
            move |dialog: &gtk::Dialog, binding: String| {
                let key = normalized(&binding);
                let owners: Vec<_> = rows
                    .iter()
                    .enumerate()
                    .filter_map(|(owner, row)| {
                        (owner != index && normalized(&row.value.borrow()) == key).then_some(owner)
                    })
                    .collect();
                if owners.is_empty() {
                    rows[index].set(binding);
                    dialog.close();
                } else {
                    let names = owners
                        .iter()
                        .map(|owner| rows[*owner].title)
                        .collect::<Vec<_>>()
                        .join(", ");
                    hint.set_text(&format!(
                        "{} is assigned to {names}. Reassign it to {}?",
                        label(&binding),
                        rows[index].title
                    ));
                    *conflict.borrow_mut() = Some((binding, owners));
                    clear.set_visible(false);
                    reset.set_visible(false);
                    reassign.set_visible(true);
                }
            }
        };
        let response_rows = rows.clone();
        let response_conflict = conflict.clone();
        let response_propose = propose.clone();
        dialog.connect_response(move |dialog, response| {
            match response {
                gtk::ResponseType::Other(1) => {
                    response_propose(dialog, response_rows[index].default.to_owned());
                    return;
                }
                gtk::ResponseType::Reject => response_rows[index].set(String::new()),
                gtk::ResponseType::Accept => {
                    if let Some((binding, owners)) = response_conflict.borrow_mut().take() {
                        for owner in owners {
                            response_rows[owner].set(String::new());
                        }
                        response_rows[index].set(binding);
                    }
                }
                _ => {}
            }
            dialog.close();
        });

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
            if conflict.borrow().is_some() {
                return glib::Propagation::Proceed;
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
                    propose(&dialog, binding);
                } else {
                    hint.set_text("This key cannot be used. Try another key or press Esc.");
                }
            }
            glib::Propagation::Stop
        });
        dialog.add_controller(keys);
        dialog.present();
    });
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

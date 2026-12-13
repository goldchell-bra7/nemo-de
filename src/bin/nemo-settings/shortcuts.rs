use gtk::{gdk, glib, prelude::*};
use nemo_de::keyboard::{layout_switch_preset, LAYOUT_SWITCH_ACTION, LAYOUT_SWITCH_DEFAULT};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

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
    if let Some((label, _)) = layout_switch_preset(binding) {
        return label.into();
    }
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

enum Action {
    BuiltIn {
        id: &'static str,
        default: &'static str,
    },
    App(String),
    Command(String),
}

struct ShortcutRow {
    action: RefCell<Action>,
    value: RefCell<String>,
    heading: gtk::Label,
    button: glib::WeakRef<gtk::Button>,
}

#[derive(Clone, Default)]
pub struct Shortcuts(Rc<RefCell<Vec<Rc<ShortcutRow>>>>);

impl Shortcuts {
    pub fn save_into(&self, config: &mut nemo_de::Config) {
        config.app_shortcuts.clear();
        config.command_shortcuts.clear();
        for row in self.0.borrow().iter() {
            let key = row.value.borrow().clone();
            match &*row.action.borrow() {
                Action::BuiltIn { id, .. } => {
                    config.shortcuts.insert((*id).into(), key);
                }
                Action::App(app_id) => config.app_shortcuts.push(nemo_de::AppShortcut {
                    app_id: app_id.clone(),
                    key,
                }),
                Action::Command(command) => {
                    config.command_shortcuts.push(nemo_de::CommandShortcut {
                        command: command.clone(),
                        key,
                    })
                }
            }
        }
    }

    fn append(
        &self,
        parent: &gtk::ApplicationWindow,
        page: &gtk::Box,
        action: Action,
        title: String,
        key: &str,
    ) -> gtk::Button {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let heading = super::settings_label(&title);
        if matches!(&action, Action::Command(_)) {
            heading.set_ellipsize(gtk::pango::EllipsizeMode::End);
            heading.set_tooltip_text(Some(&title));
        }
        heading.set_hexpand(true);
        let button = gtk::Button::with_label(&label(key));
        button.set_tooltip_text(Some("Change shortcut"));
        row.append(&heading);
        row.append(&button);
        let custom = !matches!(&action, Action::BuiltIn { .. });
        let state = Rc::new(ShortcutRow {
            action: RefCell::new(action),
            heading,
            value: RefCell::new(key.to_owned()),
            button: button.downgrade(),
        });
        self.0.borrow_mut().push(state.clone());
        connect_recorder(parent, &button, self.0.clone(), state.clone());
        if custom {
            let edit = gtk::Button::with_label("Edit");
            let weak_parent = parent.downgrade();
            let edited = state.clone();
            edit.connect_clicked(move |_| {
                if let Some(parent) = weak_parent.upgrade() {
                    edited.edit_action(&parent);
                }
            });
            row.append(&edit);
            let remove = gtk::Button::with_label("Remove");
            remove.set_tooltip_text(Some("Remove shortcut"));
            let weak_row = row.downgrade();
            let weak_page = page.downgrade();
            let rows = self.0.clone();
            remove.connect_clicked(move |_| {
                rows.borrow_mut()
                    .retain(|existing| !Rc::ptr_eq(existing, &state));
                if let (Some(page), Some(row)) = (weak_page.upgrade(), weak_row.upgrade()) {
                    page.remove(&row);
                }
            });
            row.append(&remove);
        }
        page.append(&row);
        button
    }
}

impl ShortcutRow {
    fn edit_action(self: &Rc<Self>, parent: &gtk::ApplicationWindow) {
        let state = self.clone();
        match &*self.action.borrow() {
            Action::App(current) => choose_app(parent, Some(current), move |name, id| {
                state.heading.set_text(&name);
                *state.action.borrow_mut() = Action::App(id);
            }),
            Action::Command(current) => choose_command(parent, Some(current), move |command| {
                state.heading.set_text(&command);
                state.heading.set_tooltip_text(Some(&command));
                *state.action.borrow_mut() = Action::Command(command);
            }),
            Action::BuiltIn { .. } => {}
        }
    }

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
) -> Shortcuts {
    let shortcuts = Shortcuts::default();
    let custom = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.append(&super::settings_label("Custom shortcuts"));
    let add_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let add = gtk::Button::with_label("Add Application Shortcut");
    add.set_halign(gtk::Align::Start);
    add_row.append(&add);
    let add_command = gtk::Button::with_label("Add Command Shortcut");
    add_row.append(&add_command);
    page.append(&add_row);
    page.append(&custom);
    for shortcut in &config.app_shortcuts {
        let title = gtk::gio::DesktopAppInfo::new(&shortcut.app_id)
            .map(|app| app.display_name().to_string())
            .unwrap_or_else(|| shortcut.app_id.clone());
        shortcuts.append(
            parent,
            &custom,
            Action::App(shortcut.app_id.clone()),
            title,
            &shortcut.key,
        );
    }
    for shortcut in &config.command_shortcuts {
        shortcuts.append(
            parent,
            &custom,
            Action::Command(shortcut.command.clone()),
            shortcut.command.clone(),
            &shortcut.key,
        );
    }
    let weak_parent = parent.downgrade();
    let weak_custom = custom.downgrade();
    let custom_shortcuts = shortcuts.clone();
    add_command.connect_clicked(move |_| {
        if let (Some(parent), Some(custom)) = (weak_parent.upgrade(), weak_custom.upgrade()) {
            let weak_parent = parent.downgrade();
            let weak_custom = custom.downgrade();
            let shortcuts = custom_shortcuts.clone();
            choose_command(&parent, None, move |command| {
                if let (Some(parent), Some(custom)) = (weak_parent.upgrade(), weak_custom.upgrade())
                {
                    shortcuts
                        .append(
                            &parent,
                            &custom,
                            Action::Command(command.clone()),
                            command,
                            "",
                        )
                        .emit_clicked();
                }
            });
        }
    });
    let weak_parent = parent.downgrade();
    let weak_custom = custom.downgrade();
    let custom_shortcuts = shortcuts.clone();
    add.connect_clicked(move |_| {
        if let (Some(parent), Some(custom)) = (weak_parent.upgrade(), weak_custom.upgrade()) {
            let weak_parent = parent.downgrade();
            let weak_custom = custom.downgrade();
            let shortcuts = custom_shortcuts.clone();
            choose_app(&parent, None, move |name, id| {
                if let (Some(parent), Some(custom)) = (weak_parent.upgrade(), weak_custom.upgrade())
                {
                    shortcuts
                        .append(&parent, &custom, Action::App(id), name, "")
                        .emit_clicked();
                }
            });
        }
    });
    page.append(&super::settings_label("Desktop shortcuts"));
    for &(id, title, default, _) in nemo_de::SHORTCUTS {
        let initial = config.shortcuts.get(id).map_or(default, String::as_str);
        shortcuts.append(
            parent,
            page,
            Action::BuiltIn { id, default },
            title.into(),
            initial,
        );
    }
    shortcuts
}

fn choose_command(
    parent: &gtk::ApplicationWindow,
    current: Option<&str>,
    accept: impl Fn(String) + 'static,
) {
    let dialog = gtk::Dialog::builder()
        .title(if current.is_some() {
            "Edit Command"
        } else {
            "Enter Command"
        })
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    let add = dialog.add_button(
        if current.is_some() {
            "Save"
        } else {
            "Add Shortcut"
        },
        gtk::ResponseType::Accept,
    );
    add.set_sensitive(current.is_some_and(nemo_de::valid_shortcut_command));
    dialog.set_default_response(gtk::ResponseType::Accept);
    let entry = gtk::Entry::builder()
        .placeholder_text("Command")
        .width_chars(36)
        .activates_default(true)
        .build();
    entry.set_text(current.unwrap_or_default());
    let body = dialog.content_area();
    body.set_spacing(8);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.append(&super::settings_label("Enter the shell command to run."));
    body.append(&entry);
    entry.connect_changed(move |entry| {
        add.set_sensitive(nemo_de::valid_shortcut_command(entry.text().as_str()));
    });
    let command_entry = entry.clone();
    dialog.connect_response(move |dialog, response| {
        let command = command_entry.text().to_string();
        dialog.close();
        if response == gtk::ResponseType::Accept && nemo_de::valid_shortcut_command(&command) {
            accept(command);
        }
    });
    dialog.present();
    entry.grab_focus();
}

fn choose_app(
    parent: &gtk::ApplicationWindow,
    current: Option<&str>,
    accept: impl Fn(String, String) + 'static,
) {
    let mut apps: Vec<_> = gtk::gio::AppInfo::all()
        .into_iter()
        .filter(|app| app.should_show())
        .filter_map(|app| {
            let id = app.id()?;
            gtk::gio::DesktopAppInfo::new(&id)?;
            Some((app.display_name().to_string(), id.to_string()))
        })
        .collect();
    apps.sort_by_cached_key(|(name, id)| (name.to_lowercase(), id.clone()));
    apps.dedup();
    let names: Vec<_> = apps.iter().map(|(name, _)| name.as_str()).collect();
    let chooser = gtk::DropDown::from_strings(&names);
    chooser.set_enable_search(true);
    if let Some(index) = current.and_then(|id| apps.iter().position(|(_, app_id)| app_id == id)) {
        chooser.set_selected(index as u32);
    }
    let dialog = gtk::Dialog::builder()
        .title(if current.is_some() {
            "Change Application"
        } else {
            "Choose Application"
        })
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    let add = dialog.add_button(
        if current.is_some() {
            "Save"
        } else {
            "Add Shortcut"
        },
        gtk::ResponseType::Accept,
    );
    add.set_sensitive(!apps.is_empty());
    let body = dialog.content_area();
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.set_margin_start(16);
    body.set_margin_end(16);
    if apps.is_empty() {
        body.append(&super::settings_label("No installed applications found."));
    } else {
        body.append(&chooser);
    }
    let selected_app = chooser.clone();
    dialog.connect_response(move |dialog, response| {
        dialog.close();
        if response == gtk::ResponseType::Accept {
            if let Some((name, id)) = apps.get(selected_app.selected() as usize) {
                accept(name.clone(), id.clone());
            }
        }
    });
    dialog.present();
    chooser.grab_focus();
}

fn modifier_switch(key: gdk::Key, mut state: gdk::ModifierType) -> Option<&'static str> {
    state &= gdk::ModifierType::ALT_MASK
        | gdk::ModifierType::CONTROL_MASK
        | gdk::ModifierType::SHIFT_MASK
        | gdk::ModifierType::SUPER_MASK
        | gdk::ModifierType::HYPER_MASK
        | gdk::ModifierType::META_MASK;
    state |= match key {
        gdk::Key::Shift_L | gdk::Key::Shift_R => gdk::ModifierType::SHIFT_MASK,
        gdk::Key::Control_L | gdk::Key::Control_R => gdk::ModifierType::CONTROL_MASK,
        gdk::Key::Alt_L | gdk::Key::Alt_R => gdk::ModifierType::ALT_MASK,
        _ => return None,
    };
    match state {
        flags if flags == (gdk::ModifierType::ALT_MASK | gdk::ModifierType::SHIFT_MASK) => {
            Some(LAYOUT_SWITCH_DEFAULT)
        }
        flags if flags == (gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK) => {
            Some("xkb-ctrl-shift")
        }
        flags if flags == (gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) => {
            Some("xkb-ctrl-alt")
        }
        _ => None,
    }
}

fn connect_recorder(
    parent: &gtk::ApplicationWindow,
    button: &gtk::Button,
    rows: Rc<RefCell<Vec<Rc<ShortcutRow>>>>,
    row: Rc<ShortcutRow>,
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
        clear.set_sensitive(!row.value.borrow().is_empty());
        let reset = dialog.add_button("Restore Default", gtk::ResponseType::Other(1));
        reset.set_visible(matches!(&*row.action.borrow(), Action::BuiltIn { .. }));
        let reassign = dialog.add_button("Reassign", gtk::ResponseType::Accept);
        reassign.set_visible(false);
        dialog.set_default_response(gtk::ResponseType::Cancel);
        let conflict = Rc::new(RefCell::new(None::<(String, Vec<Rc<ShortcutRow>>)>));
        let body = dialog.content_area();
        body.set_margin_top(16);
        body.set_margin_bottom(16);
        body.set_margin_start(16);
        body.set_margin_end(16);
        let layout_switch = matches!(&*row.action.borrow(), Action::BuiltIn { id, .. } if *id == LAYOUT_SWITCH_ACTION);
        let hint = super::settings_label(if layout_switch {
            "Press a shortcut, or hold Alt+Shift, Ctrl+Shift or Ctrl+Alt and release. Esc cancels."
        } else {
            "Press the new shortcut. Press Esc to cancel."
        });
        body.append(&super::settings_label(&format!(
            "Shortcut for {}",
            row.heading.text()
        )));
        body.append(&hint);

        let propose = {
            let rows = rows.clone();
            let row = row.clone();
            let conflict = conflict.clone();
            let hint = hint.clone();
            move |dialog: &gtk::Dialog, binding: String| {
                let key = normalized(&binding);
                let owners: Vec<_> = rows
                    .borrow()
                    .iter()
                    .filter(|owner| {
                        !Rc::ptr_eq(owner, &row) && normalized(&owner.value.borrow()) == key
                    })
                    .cloned()
                    .collect();
                if owners.is_empty() {
                    row.set(binding);
                    dialog.close();
                } else {
                    let names = owners
                        .iter()
                        .map(|owner| owner.heading.text().to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    hint.set_text(&format!(
                        "{} is assigned to {names}. Reassign it to {}?",
                        label(&binding),
                        row.heading.text()
                    ));
                    *conflict.borrow_mut() = Some((binding, owners));
                    clear.set_visible(false);
                    reset.set_visible(false);
                    reassign.set_visible(true);
                }
            }
        };
        let response_row = row.clone();
        let response_conflict = conflict.clone();
        let response_propose = propose.clone();
        dialog.connect_response(move |dialog, response| {
            match response {
                gtk::ResponseType::Other(1) => {
                    if let Action::BuiltIn { default, .. } = &*response_row.action.borrow() {
                        response_propose(dialog, (*default).into());
                    }
                    return;
                }
                gtk::ResponseType::Reject => response_row.set(String::new()),
                gtk::ResponseType::Accept => {
                    if let Some((binding, owners)) = response_conflict.borrow_mut().take() {
                        for owner in owners {
                            owner.set(String::new());
                        }
                        response_row.set(binding);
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
        let pending_modifier = Rc::new(Cell::new(None::<&str>));
        if layout_switch {
            let release_pending = pending_modifier.clone();
            let release_conflict = conflict.clone();
            let release_propose = propose.clone();
            let weak_dialog = dialog.downgrade();
            keys.connect_key_released(move |_, _, _, _| {
                if let (Some(binding), Some(dialog)) = (release_pending.take(), weak_dialog.upgrade()) {
                    if release_conflict.borrow().is_none() {
                        release_propose(&dialog, binding.to_owned());
                    }
                }
            });
        }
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
                    if layout_switch {
                        pending_modifier.set(modifier_switch(key, state));
                    }
                    return glib::Propagation::Stop;
                }
                pending_modifier.set(None);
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

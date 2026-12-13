use gtk::prelude::*;
use nemo_de::keyboard::{self, Layout};
use std::{cell::RefCell, rc::Rc};

pub fn add_controls(page: &gtk::Box, saved: &str) -> Rc<RefCell<Vec<String>>> {
    let selected = Rc::new(RefCell::new(
        saved
            .split(',')
            .filter(|code| !code.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>(),
    ));
    let (mut catalog, unavailable) = match keyboard::catalog() {
        Ok(catalog) => (catalog, false),
        Err(_) => (Vec::new(), true),
    };
    for code in selected.borrow().iter() {
        if !catalog.iter().any(|layout| layout.code == *code) {
            catalog.push(Layout {
                code: code.clone(),
                title: code.clone(),
                variant: code.contains('('),
            });
        }
    }
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search keyboard layouts")
        .build();
    search.update_property(&[gtk::accessible::Property::Label("Search keyboard layouts")]);
    let variants = gtk::CheckButton::with_label("Show variants");
    page.append(&search);
    page.append(&variants);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .min_content_height(150)
        .max_content_height(150)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    page.append(&scroll);
    let status = super::settings_label("");
    page.append(&status);

    let weak_list = list.downgrade();
    let weak_search = search.downgrade();
    let weak_variants = variants.downgrade();
    let weak_status = status.downgrade();
    let picked = selected.clone();
    let populate = Rc::new(move || {
        let (Some(list), Some(search), Some(variants), Some(status)) = (
            weak_list.upgrade(),
            weak_search.upgrade(),
            weak_variants.upgrade(),
            weak_status.upgrade(),
        ) else {
            return;
        };
        while let Some(row) = list.first_child() {
            list.remove(&row);
        }
        let query = search.text().trim().to_lowercase();
        let mut shown = 0;
        for layout in &catalog {
            if !query.is_empty() {
                if !layout.title.to_lowercase().contains(&query) && !layout.code.contains(&query) {
                    continue;
                }
            } else if layout.variant
                && !variants.is_active()
                && !picked.borrow().contains(&layout.code)
            {
                continue;
            }
            let text = format!("{} ({})", layout.title, layout.code);
            let button = gtk::ToggleButton::new();
            button.add_css_class("flat");
            let item = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let name = super::settings_label(&text);
            name.set_hexpand(true);
            item.append(&name);
            let mark = gtk::Image::from_icon_name("emblem-ok-symbolic");
            item.append(&mark);
            button.set_child(Some(&item));
            button.update_property(&[gtk::accessible::Property::Label(&text)]);
            button.set_active(picked.borrow().contains(&layout.code));
            mark.set_visible(button.is_active());
            let code = layout.code.clone();
            let picked = picked.clone();
            let status = status.downgrade();
            button.connect_toggled(move |button| {
                mark.set_visible(button.is_active());
                if button.is_active() {
                    if picked.borrow().len() >= 4 {
                        button.set_active(false);
                        if let Some(status) = status.upgrade() {
                            status.set_text("Select no more than four keyboard layouts.");
                        }
                        return;
                    }
                    picked.borrow_mut().push(code.clone());
                } else {
                    picked.borrow_mut().retain(|saved| saved != &code);
                }
                if let Some(status) = status.upgrade() {
                    status.set_text("");
                }
            });
            list.append(&button);
            shown += 1;
        }
        if shown == 0 {
            list.append(&super::settings_label(if unavailable {
                "The system XKB layout catalog is unavailable."
            } else {
                "No matching layouts."
            }));
        }
        status.set_text("");
    });
    let on_search = populate.clone();
    search.connect_search_changed(move |_| on_search());
    let on_toggle = populate.clone();
    variants.connect_toggled(move |_| on_toggle());
    scroll.connect_map(move |_| populate());
    selected
}

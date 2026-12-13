#[path = "nemo-monitor/stats.rs"]
mod stats;

use gtk::{glib, prelude::*};
use stats::{Process, Sample};
use std::{cell::RefCell, collections::VecDeque, rc::Rc, sync::mpsc, time::Duration};

type History = Rc<RefCell<VecDeque<f64>>>;

fn size(bytes: f64) -> String {
    let mut value = bytes;
    let mut unit = "B";
    for next in ["KiB", "MiB", "GiB", "TiB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

fn chart(title: &str, fixed_scale: bool) -> (gtk::Box, gtk::Label, gtk::DrawingArea, History) {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    card.set_hexpand(true);
    let heading = gtk::Label::new(Some(title));
    heading.set_xalign(0.0);
    heading.add_css_class("heading");
    card.append(&heading);
    let value = gtk::Label::new(Some("Collecting…"));
    value.set_xalign(0.0);
    card.append(&value);
    let drawing = gtk::DrawingArea::new();
    drawing.set_content_height(90);
    drawing.set_tooltip_text(Some(if fixed_scale {
        "0–100%, last two minutes"
    } else {
        "Receive + send, auto-scaled, last two minutes"
    }));
    let history: History = Rc::new(RefCell::new(VecDeque::new()));
    let points = history.clone();
    drawing.set_draw_func(move |_, cr, width, height| {
        let points = points.borrow();
        let max = if fixed_scale {
            100.0
        } else {
            points.iter().copied().fold(1024.0, f64::max) * 1.15
        };
        cr.set_source_rgba(0.4, 0.6, 0.85, 0.15);
        for n in 1..4 {
            let y = height as f64 * n as f64 / 4.0;
            cr.move_to(0.0, y);
            cr.line_to(width as f64, y);
        }
        let _ = cr.stroke();
        cr.set_source_rgb(0.35, 0.64, 0.92);
        cr.set_line_width(2.0);
        for (i, value) in points.iter().enumerate() {
            let x = width as f64 * (60 - points.len() + i) as f64 / 59.0;
            let y = height as f64 * (1.0 - (value / max).clamp(0.0, 1.0));
            if i == 0 {
                cr.move_to(x, y);
            } else {
                cr.line_to(x, y);
            }
        }
        let _ = cr.stroke();
    });
    card.append(&drawing);
    (card, value, drawing, history)
}

fn push(history: &History, value: f64) {
    let mut history = history.borrow_mut();
    if history.len() == 60 {
        history.pop_front();
    }
    history.push_back(value);
}

fn render(
    list: &gtk::ListBox,
    sample: &Sample,
    query: &str,
    sort: u32,
    selected: &Rc<RefCell<Option<Process>>>,
    rows: &Rc<RefCell<Vec<Process>>>,
) {
    let restore_focus = list.selected_row().is_some_and(|row| row.has_focus());
    let old_pid = selected.borrow().as_ref().map(|p| (p.pid, p.started));
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    rows.borrow_mut().clear();
    let query = query.to_lowercase();
    let mut processes: Vec<_> = sample
        .processes
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&query) || p.pid.to_string().contains(&query))
        .collect();
    processes.sort_by(|a, b| match sort {
        1 => b.memory.cmp(&a.memory).then(a.pid.cmp(&b.pid)),
        2 => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.pid.cmp(&b.pid)),
        3 => a.pid.cmp(&b.pid),
        _ => b
            .cpu
            .total_cmp(&a.cpu)
            .then(b.memory.cmp(&a.memory))
            .then(a.pid.cmp(&b.pid)),
    });
    for p in processes {
        let row = gtk::ListBoxRow::new();
        let columns = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        columns.set_margin_top(5);
        columns.set_margin_bottom(5);
        columns.set_margin_start(10);
        columns.set_margin_end(10);
        let name = gtk::Label::new(Some(&p.name));
        name.set_hexpand(true);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_width_chars(16);
        name.set_tooltip_text(Some(&p.name));
        columns.append(&name);
        for (text, width) in [
            (p.pid.to_string(), 8),
            (format!("{:.1}%", p.cpu), 9),
            (size(p.memory as f64), 13),
        ] {
            let label = gtk::Label::new(Some(&text));
            label.set_width_chars(width);
            label.set_xalign(1.0);
            columns.append(&label);
        }
        row.set_child(Some(&columns));
        rows.borrow_mut().push(p.clone());
        list.append(&row);
        if old_pid == Some((p.pid, p.started)) {
            list.select_row(Some(&row));
            if restore_focus {
                row.grab_focus();
            }
        }
    }
    if list.selected_row().is_none() {
        *selected.borrow_mut() = None;
    }
}

fn main() {
    // Software rendering keeps resource usage predictable on virtual GPUs.
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    let app = gtk::Application::builder()
        .application_id("org.nemode.Monitor")
        .build();
    app.connect_activate(build);
    app.run();
}

fn build(app: &gtk::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_enable_animations(false);
    }
    if let Ok(config) = nemo_de::load_config() {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(config.theme == "dark");
        }
    }
    let css = gtk::CssProvider::new();
    css.load_from_data(".card { background: alpha(@theme_fg_color, 0.045); border: 1px solid alpha(@theme_fg_color, 0.12); border-radius: 10px; padding: 12px; } .heading { font-weight: bold; } .processes { border-radius: 8px; } .processes label { font-feature-settings: 'tnum'; }");
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("NemoDE System Monitor")
        .default_width(790)
        .default_height(610)
        .build();
    let header = gtk::HeaderBar::new();
    window.set_titlebar(Some(&header));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    cards.set_homogeneous(true);
    let (cpu_card, cpu_label, cpu_chart, cpu_history) = chart("CPU", true);
    let (mem_card, mem_label, mem_chart, mem_history) = chart("Memory", true);
    let (net_card, net_label, net_chart, net_history) = chart("Network", false);
    for card in [&cpu_card, &mem_card, &net_card] {
        cards.append(card);
    }
    root.append(&cards);
    let status = gtk::Label::new(Some("Collecting system statistics…"));
    status.set_xalign(0.0);
    status.add_css_class("dim-label");
    root.append(&status);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search name or PID…")
        .hexpand(true)
        .build();
    let sort = gtk::DropDown::from_strings(&["CPU usage", "Memory usage", "Name", "PID"]);
    let paused = gtk::ToggleButton::with_label("Pause");
    toolbar.append(&search);
    toolbar.append(&sort);
    toolbar.append(&paused);
    root.append(&toolbar);
    let headings = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    headings.set_margin_start(10);
    headings.set_margin_end(10);
    let name = gtk::Label::new(Some("Process"));
    name.set_hexpand(true);
    name.set_xalign(0.0);
    headings.append(&name);
    for (text, width) in [("PID", 8), ("CPU", 9), ("Memory", 13)] {
        let label = gtk::Label::new(Some(text));
        label.set_width_chars(width);
        label.set_xalign(1.0);
        headings.append(&label);
    }
    root.append(&headings);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("processes");
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    root.append(&scroll);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let note = gtk::Label::new(Some(
        "CPU: % of total capacity · History: 2 min · Refresh: 2 s",
    ));
    note.set_hexpand(true);
    note.set_xalign(0.0);
    note.add_css_class("dim-label");
    let end = gtk::Button::with_label("End Process…");
    end.set_sensitive(false);
    footer.append(&note);
    footer.append(&end);
    root.append(&footer);
    window.set_child(Some(&root));
    let selected: Rc<RefCell<Option<Process>>> = Rc::new(RefCell::new(None));
    let rows: Rc<RefCell<Vec<Process>>> = Rc::new(RefCell::new(Vec::new()));
    let latest = Rc::new(RefCell::new(Sample::default()));
    let update: Rc<dyn Fn()> = {
        let list = list.clone();
        let search = search.clone();
        let sort = sort.clone();
        let latest = latest.clone();
        let selected = selected.clone();
        let rows = rows.clone();
        Rc::new(move || {
            render(
                &list,
                &latest.borrow(),
                search.text().as_str(),
                sort.selected(),
                &selected,
                &rows,
            )
        })
    };
    let refresh = update.clone();
    search.connect_search_changed(move |_| refresh());
    let refresh = update.clone();
    sort.connect_selected_notify(move |_| refresh());
    let button = end.clone();
    let selection = selected.clone();
    list.connect_row_selected(move |_, row| {
        *selection.borrow_mut() = row.and_then(|r| rows.borrow().get(r.index() as usize).cloned());
        button.set_sensitive(selection.borrow().is_some());
    });
    let parent = window.clone();
    end.connect_clicked(move |_| {
        let Some(process) = selected.borrow().clone() else {
            return;
        };
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&parent)
            .modal(true)
            .message_type(gtk::MessageType::Question)
            .buttons(gtk::ButtonsType::None)
            .text(format!("End {} (PID {})?", process.name, process.pid))
            .secondary_text("The application will be asked to quit. Unsaved work may be lost.")
            .build();
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.add_button("End Process", gtk::ResponseType::Accept);
        dialog.set_default_response(gtk::ResponseType::Cancel);
        let parent = parent.clone();
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Err(error) = stats::terminate(&process) {
                    let error_dialog = gtk::MessageDialog::builder()
                        .transient_for(&parent)
                        .modal(true)
                        .message_type(gtk::MessageType::Error)
                        .buttons(gtk::ButtonsType::Close)
                        .text("Could not end process")
                        .secondary_text(error.to_string())
                        .build();
                    error_dialog.connect_response(|dialog, _| dialog.close());
                    error_dialog.present();
                }
            }
            dialog.close();
        });
        dialog.present();
    });
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut reader = stats::Reader::default();
        loop {
            match sender.try_send(reader.read()) {
                Err(mpsc::TrySendError::Disconnected(_)) => break,
                _ => std::thread::sleep(Duration::from_secs(2)),
            }
        }
    });
    let weak = window.downgrade();
    glib::timeout_add_local(Duration::from_millis(200), move || {
        if weak.upgrade().is_none() {
            return glib::ControlFlow::Break;
        }
        if let Ok(result) = receiver.try_recv() {
            if paused.is_active() {
                status.set_text("Paused");
                return glib::ControlFlow::Continue;
            }
            match result {
                Ok(sample) => {
                    cpu_label.set_text(&if sample.ready {
                        format!("{:.1}%", sample.cpu)
                    } else {
                        "Collecting…".into()
                    });
                    mem_label.set_text(&format!(
                        "{} / {}",
                        size(sample.memory as f64),
                        size(sample.memory_total as f64)
                    ));
                    net_label.set_text(&format!(
                        "↓ {}/s  ↑ {}/s",
                        size(sample.received),
                        size(sample.sent)
                    ));
                    status.set_text(&format!(
                        "{} processes · Swap: {} / {}",
                        sample.processes.len(),
                        size(sample.swap as f64),
                        size(sample.swap_total as f64)
                    ));
                    if sample.ready {
                        push(&cpu_history, sample.cpu);
                        push(
                            &mem_history,
                            100.0 * sample.memory as f64 / sample.memory_total.max(1) as f64,
                        );
                        push(&net_history, sample.received + sample.sent);
                        cpu_chart.queue_draw();
                        mem_chart.queue_draw();
                        net_chart.queue_draw();
                    }
                    *latest.borrow_mut() = sample;
                    update();
                }
                Err(error) => {
                    status.set_text(&format!("Could not read system statistics: {error}"))
                }
            }
        }
        glib::ControlFlow::Continue
    });
    window.present();
}

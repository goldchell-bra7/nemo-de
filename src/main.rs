use nemo_de::{generate, launcher, load_config, reload_appearance, screenshot, session, terminal};
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_else(|| "session".into());
    let result = match command.as_str() {
        "session" => session(),
        "monitor" => Err(Command::new("nemo-monitor").exec()),
        "settings" => Err(Command::new("nemo-settings").exec()),
        "screenshot" => screenshot(false),
        "screenshot-region" => screenshot(true),
        "terminal" => terminal(),
        #[cfg(feature = "settings")]
        "network" => Err(Command::new("nemo-settings").arg("--network").exec()),
        #[cfg(not(feature = "settings"))]
        "network" => nemo_de::network_tools(),
        "restore-displays" => nemo_de::display::restore(),
        "display-preview" => std::env::args()
            .nth(2)
            .ok_or_else(|| std::io::Error::other("Missing display settings"))
            .and_then(|settings| nemo_de::display::preview(&settings)),
        "network-tools" => nemo_de::network_tools(),
        #[cfg(feature = "settings")]
        "bluetooth" => Err(Command::new("nemo-settings").arg("--bluetooth").exec()),
        #[cfg(not(feature = "settings"))]
        "bluetooth" => nemo_de::bluetooth(),
        "bluetooth-tools" => nemo_de::bluetooth(),
        "files" => nemo_de::open_home_folder(),
        "launcher" => launcher(),
        "run-shortcut-command" => std::env::args()
            .nth(2)
            .and_then(|encoded| String::from_utf8(gio::glib::base64_decode(&encoded).to_vec()).ok())
            .filter(|command| nemo_de::valid_shortcut_command(command))
            .ok_or_else(|| std::io::Error::other("Invalid shortcut command"))
            .and_then(|command| Err(Command::new("sh").args(["-c", &command]).exec())),
        "cycle-keyboard-layout" => nemo_de::cycle_keyboard_layout(),
        "keyboard-layout" => std::env::args()
            .nth(2)
            .ok_or_else(|| std::io::Error::other("Missing keyboard layout"))
            .and_then(|code| nemo_de::select_keyboard_layout(&code)),
        "lock" => nemo_de::lock(),
        "suspend" => nemo_de::suspend(),
        "calendar" => Err(Command::new("nemo-launcher").arg("--calendar").exec()),
        "apply" => load_config()
            .and_then(|config| generate(&config))
            .and_then(|_| reload_appearance()),
        _ => {
            eprintln!("Usage: nemo-de [session|settings|monitor|files|network|bluetooth|launcher|calendar|lock|suspend|screenshot|screenshot-region|apply]");
            std::process::exit(2);
        }
    };
    if let Err(error) = result {
        eprintln!("nemo-de: {error}");
        std::process::exit(1);
    }
}

use std::io;
use std::path::{Path, PathBuf};

pub const LAYOUT_SWITCH_ACTION: &str = "layout-switch";
pub const LAYOUT_SWITCH_DEFAULT: &str = "xkb-alt-shift";

pub fn layout_switch_preset(binding: &str) -> Option<(&'static str, &'static str)> {
    match binding {
        LAYOUT_SWITCH_DEFAULT => Some(("Alt+Shift", "grp:alt_shift_toggle")),
        "xkb-ctrl-shift" => Some(("Ctrl+Shift", "grp:ctrl_shift_toggle")),
        "xkb-ctrl-alt" => Some(("Ctrl+Alt", "grp:ctrl_alt_toggle")),
        _ => None,
    }
}

pub struct Layout {
    pub code: String,
    pub title: String,
    pub variant: bool,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn parts(code: &str) -> Option<(&str, &str)> {
    match code.split_once('(') {
        Some((layout, variant)) => {
            let variant = variant.strip_suffix(')')?;
            (valid_id(layout) && valid_id(variant)).then_some((layout, variant))
        }
        None => valid_id(code).then_some((code, "")),
    }
}

pub(crate) fn configured_layouts(value: &str) -> io::Result<Vec<&str>> {
    let mut layouts = Vec::new();
    if value.is_empty() {
        return Ok(layouts);
    }
    for code in value.split(',') {
        if parts(code).is_none() {
            return Err(io::Error::other("Invalid keyboard layout"));
        }
        if !layouts.contains(&code) {
            layouts.push(code);
        }
    }
    if layouts.len() > 4 {
        return Err(io::Error::other(
            "Select no more than four keyboard layouts.",
        ));
    }
    Ok(layouts)
}

pub(crate) fn write_order(layouts: &[&str]) -> String {
    let (names, variants): (Vec<_>, Vec<_>) = layouts.iter().filter_map(|code| parts(code)).unzip();
    format!(
        "XKB_DEFAULT_LAYOUT={}\nXKB_DEFAULT_VARIANT={}\n",
        names.join(","),
        variants.join(",")
    )
}

pub(crate) fn read_order(environment: &str) -> Vec<String> {
    let assignment = |name: &str| {
        environment
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .unwrap_or_default()
    };
    let mut variants = assignment("XKB_DEFAULT_VARIANT=").split(',');
    assignment("XKB_DEFAULT_LAYOUT=")
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| match variants.next() {
            Some(variant) if !variant.is_empty() => format!("{name}({variant})"),
            _ => name.to_owned(),
        })
        .collect()
}

pub fn catalog() -> io::Result<Vec<Layout>> {
    let paths = std::env::var_os("XKB_CONFIG_ROOT")
        .filter(|root| !root.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain(
            ["/usr/share/xkeyboard-config-2", "/usr/share/X11/xkb"]
                .into_iter()
                .map(PathBuf::from),
        );
    for root in paths {
        if let Some(text) = read_catalog(&root) {
            let mut layouts = parse_catalog(&text);
            if !layouts.is_empty() {
                layouts.sort_by_cached_key(|layout| {
                    (layout.title.to_lowercase(), layout.code.clone())
                });
                return Ok(layouts);
            }
        }
    }
    Err(io::Error::other(
        "The system XKB layout catalog is unavailable.",
    ))
}

fn read_catalog(root: &Path) -> Option<String> {
    std::fs::read_to_string(root.join("rules/evdev.lst")).ok()
}

fn parse_catalog(text: &str) -> Vec<Layout> {
    let mut section = "";
    let mut layouts = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('!') {
            section = header.trim();
            continue;
        }
        let Some((id, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let rest = rest.trim();
        match section {
            "layout" if valid_id(id) && !rest.is_empty() => layouts.push(Layout {
                code: id.into(),
                title: rest.into(),
                variant: false,
            }),
            "variant" if valid_id(id) => {
                if let Some((layout, title)) = rest.split_once(':') {
                    if valid_id(layout.trim()) && !title.trim().is_empty() {
                        layouts.push(Layout {
                            code: format!("{}({id})", layout.trim()),
                            title: title.trim().into(),
                            variant: true,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    layouts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_includes_base_layouts_and_variants() {
        let entries = parse_catalog("! layout\n us English (US)\n jp Japanese\n! variant\n dvorak us: English (Dvorak)\n phonetic-alt am: Armenian (alt. phonetic)\n! option\n grp:test ignored\n");
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.code.as_str())
                .collect::<Vec<_>>(),
            ["us", "jp", "us(dvorak)", "am(phonetic-alt)"]
        );
    }

    #[test]
    fn variant_slots_and_legacy_orders_round_trip() {
        let layouts = configured_layouts("jp,us(dvorak),am(phonetic-alt),us").unwrap();
        let environment = write_order(&layouts);
        assert_eq!(
            environment,
            "XKB_DEFAULT_LAYOUT=jp,us,am,us\nXKB_DEFAULT_VARIANT=,dvorak,phonetic-alt,\n"
        );
        assert_eq!(read_order(&environment), layouts);
        assert_eq!(read_order("XKB_DEFAULT_LAYOUT=ru,us\n"), ["ru", "us"]);
        assert!(configured_layouts("us(bad');").is_err());
        assert!(configured_layouts("us,ru,gb,fr,jp").is_err());
    }
}

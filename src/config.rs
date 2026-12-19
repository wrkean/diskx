use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use crossterm::event::KeyCode;

use crate::input::{Action, Keymap, default_bindings, key_label, parse_key_name};

pub const DEFAULT_CONFIG: &str = r#"# diskx configuration
#
# [keymap] binds actions to keys. Each value is either a single key string
# or a list of key strings; use [] to disable an action.
#
# Key names: a single character ("j", "G", " "), or one of Enter, Esc,
# Backspace, Tab, Space, Up, Down, Left, Right, Home, End, PageUp, PageDown,
# Delete, Insert, F1..F12.
#
# q, Esc, Q (quit / quit-and-cd), / (filter), ? (help) and y (delete confirmation) are fixed.

[keymap]
next = ["j", "Down"]
previous = ["k", "Up"]
expand = ["l", "Right"]
enter = "Enter"
up = ["h", "Left", "Backspace", "u"]
first = ["g"]
last = ["G"]
delete = ["d"]
zoxide = ["z"]
"#;

pub struct ConfigLoad {
    pub keymap: Keymap,
    pub notice: Option<String>,
}

pub fn default_path() -> Option<PathBuf> {
    if let Some(directory) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(directory).join("diskx").join("config.toml"));
    }
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/diskx/config.toml"))
}

/// Read the config, creating it with defaults on first use. Never fails:
/// problems are reported through `notice` and the default keymap is used.
pub fn load_or_init(config_path: Option<PathBuf>) -> ConfigLoad {
    let Some(path) = config_path.or_else(default_path) else {
        return ConfigLoad {
            keymap: Keymap::default(),
            notice: Some("Cannot locate a config directory; using defaults".to_string()),
        };
    };

    match fs::read_to_string(&path) {
        Ok(text) => match parse_keymap(&text) {
            Ok(keymap) => ConfigLoad {
                keymap,
                notice: None,
            },
            Err(error) => ConfigLoad {
                keymap: Keymap::default(),
                notice: Some(format!("Config error: {error:#}; using defaults")),
            },
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ConfigLoad {
            keymap: Keymap::default(),
            notice: write_default(&path)
                .err()
                .map(|error| format!("Cannot write config {}: {error:#}", path.display())),
        },
        Err(error) => ConfigLoad {
            keymap: Keymap::default(),
            notice: Some(format!(
                "Cannot read config {}: {error}; using defaults",
                path.display()
            )),
        },
    }
}

fn write_default(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    file.write_all(DEFAULT_CONFIG.as_bytes())
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Parse a config file, overriding only the actions it mentions.
pub fn parse_keymap(text: &str) -> Result<Keymap> {
    let value: toml::Value = toml::from_str(text).context("invalid TOML")?;
    let table = value.as_table().context("config must be a TOML table")?;

    for name in table.keys() {
        if name != "keymap" {
            bail!("unknown setting `{name}`");
        }
    }

    let mut bindings = default_bindings();
    if let Some(keymap) = table.get("keymap") {
        let keymap = keymap.as_table().context("`keymap` must be a table")?;
        for (name, value) in keymap {
            let action = parse_action(name).with_context(|| format!("unknown action `{name}`"))?;
            let keys =
                parse_keys(value).with_context(|| format!("invalid binding for `{name}`"))?;
            bindings.retain(|(_, bound)| *bound != action);
            for code in keys {
                if is_reserved(code) {
                    bail!(
                        "key `{}` is reserved (q, Q, ?, / and Esc are fixed)",
                        key_label(code)
                    );
                }
                bindings.push((code, action));
            }
        }
    }

    let mut seen: Vec<(KeyCode, Action)> = Vec::new();
    for (code, action) in &bindings {
        if let Some((_, existing)) = seen.iter().find(|(key, _)| key == code) {
            if existing != action {
                bail!(
                    "key `{}` is bound to both `{}` and `{}`",
                    key_label(*code),
                    action_name(*existing),
                    action_name(*action)
                );
            }
        } else {
            seen.push((*code, *action));
        }
    }

    Ok(Keymap::new(bindings))
}

fn is_reserved(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::Char('q')
            | KeyCode::Char('Q')
            | KeyCode::Char('?')
            | KeyCode::Char('/')
            | KeyCode::Esc
    )
}

fn parse_keys(value: &toml::Value) -> Result<Vec<KeyCode>> {
    match value {
        toml::Value::String(name) => Ok(vec![parse_key(name)?]),
        toml::Value::Array(items) => items
            .iter()
            .map(|item| match item {
                toml::Value::String(name) => parse_key(name),
                _ => bail!("expected a key name string"),
            })
            .collect(),
        _ => bail!("expected a key string or an array of key strings"),
    }
}

fn parse_key(name: &str) -> Result<KeyCode> {
    parse_key_name(name).with_context(|| format!("unknown key `{name}`"))
}

fn action_name(action: Action) -> &'static str {
    match action {
        Action::SelectNext => "next",
        Action::SelectPrevious => "previous",
        Action::Expand => "expand",
        Action::Enter => "enter",
        Action::Up => "up",
        Action::SelectFirst => "first",
        Action::SelectLast => "last",
        Action::Delete => "delete",
        Action::ZoxideOpen => "zoxide",
        _ => "fixed",
    }
}

fn parse_action(name: &str) -> Option<Action> {
    Some(match name {
        "next" => Action::SelectNext,
        "previous" => Action::SelectPrevious,
        "expand" => Action::Expand,
        "enter" => Action::Enter,
        "up" => Action::Up,
        "first" => Action::SelectFirst,
        "last" => Action::SelectLast,
        "delete" => Action::Delete,
        "zoxide" => Action::ZoxideOpen,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn default_config_round_trips_to_default_keymap() {
        let parsed = parse_keymap(DEFAULT_CONFIG).unwrap();

        for (code, action) in default_bindings() {
            assert_eq!(parsed.action(code), Some(action), "binding for {code:?}");
        }
        assert_eq!(parsed.action(KeyCode::Char('x')), None);
        assert_eq!(parsed.action(KeyCode::Char('q')), None);
    }

    #[test]
    fn scalar_shorthand_and_lists_replace_the_whole_action() {
        let keymap = parse_keymap("[keymap]\nenter = \"e\"\nup = [\"x\"]\n").unwrap();

        assert_eq!(keymap.action(KeyCode::Char('e')), Some(Action::Enter));
        assert_eq!(keymap.action(KeyCode::Enter), None);
        assert_eq!(keymap.action(KeyCode::Char('x')), Some(Action::Up));
        assert_eq!(keymap.action(KeyCode::Char('h')), None);
        assert_eq!(keymap.action(KeyCode::Backspace), None);
        assert_eq!(keymap.action(KeyCode::Char('j')), Some(Action::SelectNext));
    }

    #[test]
    fn empty_list_disables_action() {
        let keymap = parse_keymap("[keymap]\ndelete = []\n").unwrap();

        assert_eq!(keymap.action(KeyCode::Char('d')), None);
    }

    #[test]
    fn invalid_settings_are_errors() {
        for (text, expected) in [
            ("[keymap]\nfoo = \"j\"\n", "unknown action"),
            ("[keymap]\nnext = \"nope\"\n", "unknown key"),
            ("[keymap]\nnext = 5\n", "invalid binding"),
            ("[keymap]\nnext = [\"j\", 5]\n", "invalid binding"),
            ("[keymap]\nnext = \"q\"\n", "reserved"),
            ("[keymap]\nnext = \"?\"\n", "reserved"),
            ("[keymap]\nnext = \"/\"\n", "reserved"),
            ("[keymap]\nnext = \"j\"\ndelete = \"j\"\n", "bound to both"),
            ("other = 1\n", "unknown setting"),
            ("keymap = 1\n", "must be a table"),
            ("not toml", "invalid TOML"),
        ] {
            let error = format!("{:#}", parse_keymap(text).unwrap_err());
            assert!(error.contains(expected), "{text:?}: {error}");
        }
    }

    #[test]
    fn creates_default_config_only_when_missing() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("nested/config.toml");

        let loaded = load_or_init(Some(path.clone()));
        assert!(loaded.notice.is_none());
        assert_eq!(loaded.keymap, Keymap::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);

        fs::write(&path, "[keymap]\nenter = \"e\"\n").unwrap();
        let loaded = load_or_init(Some(path.clone()));
        assert!(loaded.notice.is_none());
        assert_eq!(
            loaded.keymap.action(KeyCode::Char('e')),
            Some(Action::Enter)
        );
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[keymap]\nenter = \"e\"\n"
        );
    }

    #[test]
    fn invalid_config_falls_back_to_defaults_with_notice() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[keymap]\nenter = \"nope\"\n").unwrap();

        let loaded = load_or_init(Some(path));

        assert_eq!(loaded.keymap, Keymap::default());
        let notice = loaded.notice.unwrap();
        assert!(notice.contains("Config error"), "{notice}");
        assert!(notice.contains("using defaults"), "{notice}");
    }
}

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    DeleteConfirm,
    ZoxideInput,
    Filter,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SelectNext,
    SelectPrevious,
    Expand,
    Enter,
    Up,
    SelectFirst,
    SelectLast,
    Delete,
    ConfirmDelete,
    CancelDelete,
    ZoxideOpen,
    ZoxideChar(char),
    ZoxideBackspace,
    ZoxideNext,
    ZoxidePrevious,
    ZoxideAccept,
    ZoxideCancel,
    StartFilter,
    FilterChar(char),
    FilterBackspace,
    FilterAccept,
    FilterCancel,
    ToggleHelp,
    QuitCd,
    Quit,
}

/// Key bindings for normal-mode actions. Quit keys and modal keys are fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    bindings: Vec<(KeyCode, Action)>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::new(default_bindings())
    }
}

impl Keymap {
    pub fn new(bindings: Vec<(KeyCode, Action)>) -> Self {
        Self { bindings }
    }

    pub fn action(&self, code: KeyCode) -> Option<Action> {
        self.bindings
            .iter()
            .find(|(bound, _)| *bound == code)
            .map(|(_, action)| *action)
    }

    pub fn keys_for(&self, action: Action) -> Vec<KeyCode> {
        self.bindings
            .iter()
            .filter(|(_, bound)| *bound == action)
            .map(|(code, _)| *code)
            .collect()
    }
}

pub fn default_bindings() -> Vec<(KeyCode, Action)> {
    vec![
        (KeyCode::Char('j'), Action::SelectNext),
        (KeyCode::Down, Action::SelectNext),
        (KeyCode::Char('k'), Action::SelectPrevious),
        (KeyCode::Up, Action::SelectPrevious),
        (KeyCode::Char('l'), Action::Expand),
        (KeyCode::Right, Action::Expand),
        (KeyCode::Enter, Action::Enter),
        (KeyCode::Char('h'), Action::Up),
        (KeyCode::Left, Action::Up),
        (KeyCode::Backspace, Action::Up),
        (KeyCode::Char('u'), Action::Up),
        (KeyCode::Char('g'), Action::SelectFirst),
        (KeyCode::Char('G'), Action::SelectLast),
        (KeyCode::Char('d'), Action::Delete),
        (KeyCode::Char('z'), Action::ZoxideOpen),
    ]
}

/// Parse a key name from the config file. Single characters are literal
/// (case-sensitive); named keys are case-insensitive.
pub fn parse_key_name(name: &str) -> Option<KeyCode> {
    let mut chars = name.chars();
    if let (Some(character), None) = (chars.next(), chars.next()) {
        return Some(KeyCode::Char(character));
    }

    let lower = name.to_ascii_lowercase();
    let code = match lower.as_str() {
        "enter" | "return" => KeyCode::Enter,
        "esc" | "escape" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "tab" => KeyCode::Tab,
        "space" => KeyCode::Char(' '),
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" | "page-up" => KeyCode::PageUp,
        "pagedown" | "page-down" => KeyCode::PageDown,
        "delete" | "del" => KeyCode::Delete,
        "insert" | "ins" => KeyCode::Insert,
        _ => {
            let number = lower.strip_prefix('f')?.parse::<u8>().ok()?;
            if !(1..=12).contains(&number) {
                return None;
            }
            KeyCode::F(number)
        }
    };
    Some(code)
}

pub fn key_label(code: KeyCode) -> String {
    match code {
        KeyCode::Char(' ') => "Space".to_string(),
        KeyCode::Char(character) => character.to_string(),
        KeyCode::Enter => "Enter".to_string(),
        KeyCode::Esc => "Esc".to_string(),
        KeyCode::Backspace => "Backspace".to_string(),
        KeyCode::Tab => "Tab".to_string(),
        KeyCode::BackTab => "BackTab".to_string(),
        KeyCode::Up => "Up".to_string(),
        KeyCode::Down => "Down".to_string(),
        KeyCode::Left => "Left".to_string(),
        KeyCode::Right => "Right".to_string(),
        KeyCode::Home => "Home".to_string(),
        KeyCode::End => "End".to_string(),
        KeyCode::PageUp => "PageUp".to_string(),
        KeyCode::PageDown => "PageDown".to_string(),
        KeyCode::Delete => "Delete".to_string(),
        KeyCode::Insert => "Insert".to_string(),
        KeyCode::F(number) => format!("F{number}"),
        other => format!("{other:?}"),
    }
}

pub fn map_key(key: KeyEvent, mode: Mode, keymap: &Keymap) -> Option<Action> {
    if key.kind == KeyEventKind::Release {
        return None;
    }

    if mode == Mode::DeleteConfirm {
        return Some(match key.code {
            KeyCode::Char('y') => Action::ConfirmDelete,
            _ => Action::CancelDelete,
        });
    }

    if mode == Mode::Help {
        return Some(Action::ToggleHelp);
    }

    if mode == Mode::Filter {
        return match key.code {
            KeyCode::Enter => Some(Action::FilterAccept),
            KeyCode::Esc => Some(Action::FilterCancel),
            KeyCode::Backspace => Some(Action::FilterBackspace),
            KeyCode::Char(character) => Some(Action::FilterChar(character)),
            _ => None,
        };
    }

    if mode == Mode::ZoxideInput {
        return match key.code {
            KeyCode::Enter => Some(Action::ZoxideAccept),
            KeyCode::Esc => Some(Action::ZoxideCancel),
            KeyCode::Backspace => Some(Action::ZoxideBackspace),
            KeyCode::Down | KeyCode::Tab => Some(Action::ZoxideNext),
            KeyCode::Up | KeyCode::BackTab => Some(Action::ZoxidePrevious),
            KeyCode::Char(character) => Some(Action::ZoxideChar(character)),
            _ => None,
        };
    }

    match key.code {
        KeyCode::Char('?') => Some(Action::ToggleHelp),
        KeyCode::Char('/') => Some(Action::StartFilter),
        KeyCode::Char('Q') => Some(Action::QuitCd),
        KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
        code => keymap.action(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn map(code: KeyCode, mode: Mode) -> Option<Action> {
        map_key(key(code), mode, &Keymap::default())
    }

    #[test]
    fn maps_list_navigation_keys() {
        let cases = [
            (KeyCode::Char('j'), Action::SelectNext),
            (KeyCode::Down, Action::SelectNext),
            (KeyCode::Char('k'), Action::SelectPrevious),
            (KeyCode::Up, Action::SelectPrevious),
            (KeyCode::Char('l'), Action::Expand),
            (KeyCode::Right, Action::Expand),
            (KeyCode::Enter, Action::Enter),
            (KeyCode::Char('h'), Action::Up),
            (KeyCode::Left, Action::Up),
            (KeyCode::Backspace, Action::Up),
            (KeyCode::Char('u'), Action::Up),
        ];
        for (code, action) in cases {
            assert_eq!(map(code, Mode::Normal), Some(action));
        }
    }

    #[test]
    fn maps_commands_and_quit_keys() {
        let cases = [
            (KeyCode::Char('g'), Action::SelectFirst),
            (KeyCode::Char('G'), Action::SelectLast),
            (KeyCode::Char('d'), Action::Delete),
            (KeyCode::Char('z'), Action::ZoxideOpen),
            (KeyCode::Char('?'), Action::ToggleHelp),
            (KeyCode::Char('/'), Action::StartFilter),
            (KeyCode::Char('Q'), Action::QuitCd),
            (KeyCode::Char('q'), Action::Quit),
            (KeyCode::Esc, Action::Quit),
        ];
        for (code, action) in cases {
            assert_eq!(map(code, Mode::Normal), Some(action));
        }
    }

    #[test]
    fn filter_mode_edits_and_finishes_the_query() {
        let cases = [
            (KeyCode::Char('a'), Action::FilterChar('a')),
            (KeyCode::Char('/'), Action::FilterChar('/')),
            (KeyCode::Char(' '), Action::FilterChar(' ')),
            (KeyCode::Backspace, Action::FilterBackspace),
            (KeyCode::Enter, Action::FilterAccept),
            (KeyCode::Esc, Action::FilterCancel),
        ];
        for (code, action) in cases {
            assert_eq!(map(code, Mode::Filter), Some(action));
        }
        assert_eq!(map(KeyCode::Left, Mode::Filter), None);
    }

    #[test]
    fn help_mode_closes_on_any_key() {
        for code in [KeyCode::Char('?'), KeyCode::Esc, KeyCode::Char('j')] {
            assert_eq!(map(code, Mode::Help), Some(Action::ToggleHelp));
        }
    }

    #[test]
    fn parses_key_names() {
        assert_eq!(parse_key_name("j"), Some(KeyCode::Char('j')));
        assert_eq!(parse_key_name("G"), Some(KeyCode::Char('G')));
        assert_eq!(parse_key_name(" "), Some(KeyCode::Char(' ')));
        assert_eq!(parse_key_name("Enter"), Some(KeyCode::Enter));
        assert_eq!(parse_key_name("enter"), Some(KeyCode::Enter));
        assert_eq!(parse_key_name("Esc"), Some(KeyCode::Esc));
        assert_eq!(parse_key_name("space"), Some(KeyCode::Char(' ')));
        assert_eq!(parse_key_name("Down"), Some(KeyCode::Down));
        assert_eq!(parse_key_name("page-up"), Some(KeyCode::PageUp));
        assert_eq!(parse_key_name("F12"), Some(KeyCode::F(12)));
        assert_eq!(parse_key_name("f13"), None);
        assert_eq!(parse_key_name("nope"), None);
        assert_eq!(
            key_label(KeyCode::Char(' ')),
            "Space",
            "labels round-trip readable names"
        );
        assert_eq!(key_label(KeyCode::Enter), "Enter");
    }

    #[test]
    fn maps_zoxide_picker_keys() {
        assert_eq!(
            map(KeyCode::Char('z'), Mode::Normal),
            Some(Action::ZoxideOpen)
        );
        let cases = [
            (KeyCode::Char('a'), Action::ZoxideChar('a')),
            (KeyCode::Char(' '), Action::ZoxideChar(' ')),
            (KeyCode::Backspace, Action::ZoxideBackspace),
            (KeyCode::Down, Action::ZoxideNext),
            (KeyCode::Tab, Action::ZoxideNext),
            (KeyCode::Up, Action::ZoxidePrevious),
            (KeyCode::Enter, Action::ZoxideAccept),
            (KeyCode::Esc, Action::ZoxideCancel),
        ];
        for (code, action) in cases {
            assert_eq!(map(code, Mode::ZoxideInput), Some(action));
        }
        assert_eq!(
            map(KeyCode::Char('q'), Mode::ZoxideInput),
            Some(Action::ZoxideChar('q'))
        );
        assert_eq!(map(KeyCode::Left, Mode::ZoxideInput), None);
    }

    #[test]
    fn ignores_unbound_keys_and_key_releases() {
        assert_eq!(map(KeyCode::Char('x'), Mode::Normal), None);
        assert_eq!(map(KeyCode::Char('r'), Mode::Normal), None);
        let mut release = key(KeyCode::Char('j'));
        release.kind = KeyEventKind::Release;
        assert_eq!(map_key(release, Mode::Normal, &Keymap::default()), None);
    }

    #[test]
    fn delete_confirmation_only_accepts_lowercase_y() {
        assert_eq!(
            map(KeyCode::Char('y'), Mode::DeleteConfirm),
            Some(Action::ConfirmDelete)
        );
        for code in [
            KeyCode::Char('n'),
            KeyCode::Esc,
            KeyCode::Char('Y'),
            KeyCode::Enter,
            KeyCode::Char('d'),
        ] {
            assert_eq!(map(code, Mode::DeleteConfirm), Some(Action::CancelDelete));
        }
    }
}

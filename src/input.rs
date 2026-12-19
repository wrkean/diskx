use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    DeleteConfirm,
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
    QuitCd,
    Quit,
}

pub fn map_key(key: KeyEvent, mode: Mode) -> Option<Action> {
    if key.kind == KeyEventKind::Release {
        return None;
    }

    if mode == Mode::DeleteConfirm {
        return Some(match key.code {
            KeyCode::Char('y') => Action::ConfirmDelete,
            _ => Action::CancelDelete,
        });
    }

    match key.code {
        KeyCode::Char('j') | KeyCode::Down => Some(Action::SelectNext),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::SelectPrevious),
        KeyCode::Char('l') | KeyCode::Right => Some(Action::Expand),
        KeyCode::Enter => Some(Action::Enter),
        KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace | KeyCode::Char('u') => {
            Some(Action::Up)
        }
        KeyCode::Char('g') => Some(Action::SelectFirst),
        KeyCode::Char('G') => Some(Action::SelectLast),
        KeyCode::Char('d') => Some(Action::Delete),
        KeyCode::Char('Q') => Some(Action::QuitCd),
        KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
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
            assert_eq!(map_key(key(code), Mode::Normal), Some(action));
        }
    }

    #[test]
    fn maps_commands_and_quit_keys() {
        let cases = [
            (KeyCode::Char('g'), Action::SelectFirst),
            (KeyCode::Char('G'), Action::SelectLast),
            (KeyCode::Char('d'), Action::Delete),
            (KeyCode::Char('Q'), Action::QuitCd),
            (KeyCode::Char('q'), Action::Quit),
            (KeyCode::Esc, Action::Quit),
        ];
        for (code, action) in cases {
            assert_eq!(map_key(key(code), Mode::Normal), Some(action));
        }
    }

    #[test]
    fn ignores_unbound_keys_and_key_releases() {
        assert_eq!(map_key(key(KeyCode::Char('x')), Mode::Normal), None);
        assert_eq!(map_key(key(KeyCode::Char('r')), Mode::Normal), None);
        let mut release = key(KeyCode::Char('j'));
        release.kind = KeyEventKind::Release;
        assert_eq!(map_key(release, Mode::Normal), None);
    }

    #[test]
    fn delete_confirmation_only_accepts_lowercase_y() {
        assert_eq!(
            map_key(key(KeyCode::Char('y')), Mode::DeleteConfirm),
            Some(Action::ConfirmDelete)
        );
        for code in [
            KeyCode::Char('n'),
            KeyCode::Esc,
            KeyCode::Char('Y'),
            KeyCode::Enter,
            KeyCode::Char('d'),
        ] {
            assert_eq!(
                map_key(key(code), Mode::DeleteConfirm),
                Some(Action::CancelDelete)
            );
        }
    }
}

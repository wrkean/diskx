use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    DeleteConfirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    MoveLeft,
    MoveDown,
    MoveUp,
    MoveRight,
    Drill,
    Up,
    SelectLargest,
    SelectSmallest,
    Delete,
    ConfirmDelete,
    CancelDelete,
    Refresh,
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
        KeyCode::Char('h') | KeyCode::Left => Some(Action::MoveLeft),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
        KeyCode::Char('l') | KeyCode::Right => Some(Action::MoveRight),
        KeyCode::Enter => Some(Action::Drill),
        KeyCode::Backspace | KeyCode::Char('u') => Some(Action::Up),
        KeyCode::Char('g') => Some(Action::SelectLargest),
        KeyCode::Char('G') => Some(Action::SelectSmallest),
        KeyCode::Char('d') => Some(Action::Delete),
        KeyCode::Char('r') => Some(Action::Refresh),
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
    fn maps_normal_navigation_keys() {
        let cases = [
            (KeyCode::Char('h'), Action::MoveLeft),
            (KeyCode::Char('j'), Action::MoveDown),
            (KeyCode::Char('k'), Action::MoveUp),
            (KeyCode::Char('l'), Action::MoveRight),
            (KeyCode::Left, Action::MoveLeft),
            (KeyCode::Down, Action::MoveDown),
            (KeyCode::Up, Action::MoveUp),
            (KeyCode::Right, Action::MoveRight),
        ];
        for (code, action) in cases {
            assert_eq!(map_key(key(code), Mode::Normal), Some(action));
        }
    }

    #[test]
    fn maps_commands_and_quit_keys() {
        let cases = [
            (KeyCode::Enter, Action::Drill),
            (KeyCode::Backspace, Action::Up),
            (KeyCode::Char('u'), Action::Up),
            (KeyCode::Char('g'), Action::SelectLargest),
            (KeyCode::Char('G'), Action::SelectSmallest),
            (KeyCode::Char('d'), Action::Delete),
            (KeyCode::Char('r'), Action::Refresh),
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
        let mut release = key(KeyCode::Char('h'));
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

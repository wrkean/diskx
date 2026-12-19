use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::{App, DeleteDetails, Row};
use crate::input::{Action, Keymap, key_label};
use crate::scan::ScanProgress;

pub const HEADER_HEIGHT: u16 = 1;
pub const FOOTER_HEIGHT: u16 = 1;
const SIZE_COLUMN_WIDTH: usize = 10;
const PERCENT_COLUMN_WIDTH: usize = 6;
const MIN_BAR_WIDTH: usize = 8;
const MAX_BAR_WIDTH: usize = 20;
const MAX_ZOXIDE_ROWS: usize = 10;
const HELP_ACTIONS: [(Action, &str); 9] = [
    (Action::SelectNext, "next row"),
    (Action::SelectPrevious, "previous row"),
    (Action::Expand, "expand / collapse"),
    (Action::Enter, "enter directory"),
    (Action::Up, "go up"),
    (Action::SelectFirst, "first row"),
    (Action::SelectLast, "last row"),
    (Action::Delete, "delete"),
    (Action::ZoxideOpen, "zoxide jump"),
];

const ICON_FOLDER: &str = "\u{f07b}";
const ICON_FOLDER_OPEN: &str = "\u{f07c}";
const ICON_FILE: &str = "\u{f15b}";
const ICON_RUST: &str = "\u{e7a8}";
const ICON_MARKDOWN: &str = "\u{f48a}";
const ICON_TEXT: &str = "\u{f15c}";
const ICON_JSON: &str = "\u{e60b}";
const ICON_JAVASCRIPT: &str = "\u{e74e}";
const ICON_TYPESCRIPT: &str = "\u{e628}";
const ICON_PYTHON: &str = "\u{e73c}";
const ICON_TERMINAL: &str = "\u{f489}";
const ICON_C: &str = "\u{e61e}";
const ICON_CPP: &str = "\u{e61d}";
const ICON_GO: &str = "\u{e724}";
const ICON_HTML: &str = "\u{e736}";
const ICON_CSS: &str = "\u{e749}";
const ICON_IMAGE: &str = "\u{f1c5}";
const ICON_PDF: &str = "\u{f1c1}";
const ICON_ARCHIVE: &str = "\u{f1c6}";
const ICON_MUSIC: &str = "\u{f1c7}";
const ICON_VIDEO: &str = "\u{f1c8}";
const ICON_BINARY: &str = "\u{f085}";
const ICON_DATABASE: &str = "\u{f1c0}";
const ICON_GEAR: &str = "\u{f013}";
const ICON_GIT: &str = "\u{f1d3}";
const ICON_LOCK: &str = "\u{f023}";

fn split_areas(area: Rect) -> (Rect, Rect, Rect) {
    let header_height = area.height.min(HEADER_HEIGHT);
    let remaining = area.height.saturating_sub(header_height);
    let footer_height = remaining.min(FOOTER_HEIGHT);
    let body_height = remaining.saturating_sub(footer_height);

    let header = Rect::new(area.x, area.y, area.width, header_height);
    let body = Rect::new(area.x, area.y + header_height, area.width, body_height);
    let footer = Rect::new(
        area.x,
        area.y + header_height + body_height,
        area.width,
        footer_height,
    );
    (header, body, footer)
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    // Modals overlap the list; clear first so closing them leaves no artifacts.
    frame.render_widget(Clear, area);
    let (header_area, body_area, footer_area) = split_areas(area);

    draw_header(frame, header_area, app);
    draw_rows(frame, body_area, app);
    draw_footer(frame, footer_area, app);

    if let Some(details) = app.prompt_details() {
        draw_delete_modal(frame, area, &details);
    }
    draw_zoxide_picker(frame, area, app);
    draw_help(frame, area, app);
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let path = app.current_path();
    let text = format!(" {}  {}", path.display(), format_size(app.current_total()));
    let style = Style::new()
        .fg(Color::White)
        .bg(Color::DarkGray)
        .add_modifier(Modifier::BOLD);
    frame.render_widget(Paragraph::new(text).style(style), area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let status_area = Rect::new(area.x, area.y, area.width, 1);
    let (status_text, status_style) = if app.filtering {
        (
            format!(" /{}█  Enter keep  Esc clear", app.filter_query),
            Style::new()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        )
    } else if let Some(notice) = &app.notice {
        (
            format!(" ! {notice}"),
            Style::new()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )
    } else if let Some(status) = app.selected_status() {
        (
            format!(
                " {}  {}  {:.1}% of current",
                status.path,
                format_size(status.size),
                status.percent
            ),
            Style::new().fg(Color::White),
        )
    } else {
        (
            " (nothing selected)".to_string(),
            Style::new().fg(Color::Gray),
        )
    };

    let mut status_text = status_text;
    if !app.filtering && !app.filter_query.is_empty() {
        status_text.push_str(&format!("  /{}", app.filter_query));
    }
    if app.tree.unreadable > 0 {
        status_text.push_str(&format!("  |  {} entries unreadable", app.tree.unreadable));
    }
    frame.render_widget(Paragraph::new(status_text).style(status_style), status_area);
}

fn draw_rows(frame: &mut Frame, body: Rect, app: &App) {
    if body.width == 0 || body.height == 0 {
        return;
    }

    let rows = app.visible_rows();
    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new(" (empty directory)").style(Style::new().fg(Color::Gray)),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }

    let selected_index = app
        .selected
        .and_then(|id| rows.iter().position(|row| row.node_id == id))
        .unwrap_or(0);
    let height = body.height as usize;
    let scroll = selected_index.saturating_sub(height.saturating_sub(1));
    let total = app.current_total();
    let width = body.width as usize;

    for (offset, row) in rows.iter().skip(scroll).take(height).enumerate() {
        let prefix = row_prefix(*row);
        let mut line = format_row(app, *row, &prefix, total, width);
        let line_width = line.chars().count();
        if line_width < width {
            line.push_str(&" ".repeat(width - line_width));
        }
        let selected = app.selected == Some(row.node_id);
        let style = if selected {
            Style::new()
                .fg(Color::White)
                .bg(Color::Blue)
                .add_modifier(Modifier::BOLD)
        } else if row.is_dir {
            Style::new().fg(Color::Cyan)
        } else {
            Style::new().fg(Color::White)
        };
        frame.render_widget(
            Paragraph::new(line).style(style),
            Rect::new(body.x, body.y + offset as u16, body.width, 1),
        );
    }
}

fn row_prefix(row: Row) -> String {
    if row.depth == 0 {
        return if row.is_dir {
            if row.expanded { "▾ " } else { "▸ " }
        } else {
            "  "
        }
        .to_string();
    }

    let mut prefix = "  ".repeat(row.depth);
    prefix.push_str(if row.is_last { "└─ " } else { "├─ " });
    if row.is_dir {
        prefix.push_str(if row.expanded { "▾ " } else { "▸ " });
    } else {
        prefix.push_str("  ");
    }
    prefix
}

fn bar_width(width: usize) -> usize {
    if width >= 56 {
        ((width.saturating_sub(24)) / 4).clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH)
    } else {
        0
    }
}

/// Nerd Font glyph for a row. Uses the file name/extension, and falls back to
/// a generic file icon for unknown types.
pub fn icon_for(name: &str, is_dir: bool, expanded: bool) -> &'static str {
    if is_dir {
        return if expanded {
            ICON_FOLDER_OPEN
        } else {
            ICON_FOLDER
        };
    }

    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "cargo.toml" | "cargo.lock" => return ICON_RUST,
        ".gitignore" | ".gitattributes" | ".gitmodules" => return ICON_GIT,
        "makefile" | "justfile" => return ICON_TERMINAL,
        "license" | "licence" | "readme" => return ICON_TEXT,
        _ => {}
    }

    let extension = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    match extension {
        "rs" => ICON_RUST,
        "md" | "markdown" => ICON_MARKDOWN,
        "txt" | "log" | "csv" | "tsv" => ICON_TEXT,
        "json" | "jsonl" | "yaml" | "yml" | "xml" => ICON_JSON,
        "js" | "mjs" | "cjs" | "jsx" => ICON_JAVASCRIPT,
        "ts" | "tsx" => ICON_TYPESCRIPT,
        "py" | "pyi" | "ipynb" => ICON_PYTHON,
        "sh" | "bash" | "zsh" | "fish" | "nu" => ICON_TERMINAL,
        "c" | "h" => ICON_C,
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => ICON_CPP,
        "go" => ICON_GO,
        "html" | "htm" => ICON_HTML,
        "css" | "scss" | "sass" | "less" => ICON_CSS,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "bmp" | "tiff" => ICON_IMAGE,
        "pdf" => ICON_PDF,
        "zip" | "tar" | "gz" | "tgz" | "xz" | "zst" | "7z" | "rar" | "bz2" => ICON_ARCHIVE,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => ICON_MUSIC,
        "mp4" | "mkv" | "webm" | "mov" | "avi" => ICON_VIDEO,
        "bin" | "exe" | "o" | "so" | "dylib" | "a" | "dll" => ICON_BINARY,
        "db" | "sqlite" | "sqlite3" | "sql" => ICON_DATABASE,
        "toml" | "ini" | "conf" | "cfg" => ICON_GEAR,
        "lock" => ICON_LOCK,
        _ => ICON_FILE,
    }
}

fn format_row(app: &App, row: Row, prefix: &str, total: u64, width: usize) -> String {
    let node = &app.tree.nodes[row.node_id];
    let mut name = node.name.to_string_lossy().into_owned();
    if row.is_dir {
        name.push('/');
    }
    let icon = icon_for(&name, row.is_dir, row.expanded);
    let label = format!("{prefix}{icon} {name}");
    let bar_width = bar_width(width);
    let fixed = 1
        + if bar_width > 0 { bar_width + 1 } else { 0 }
        + PERCENT_COLUMN_WIDTH
        + 1
        + SIZE_COLUMN_WIDTH;
    let label_width = width.saturating_sub(fixed).max(4);
    let label = truncate_label(&label, label_width);
    let percent = if total == 0 {
        0.0
    } else {
        node.size as f64 / total as f64 * 100.0
    };

    let mut line = format!("{label:<label_width$}");
    if bar_width > 0 {
        let filled = if total == 0 || node.size == 0 {
            0
        } else {
            ((node.size as f64 / total as f64 * bar_width as f64).round() as usize)
                .clamp(1, bar_width)
        };
        line.push(' ');
        for index in 0..bar_width {
            line.push(if index < filled { '█' } else { '░' });
        }
    }
    line.push(' ');
    line.push_str(&format!("{percent:>5.1}%"));
    line.push(' ');
    line.push_str(&format!("{:>SIZE_COLUMN_WIDTH$}", format_size(node.size)));
    line
}

fn draw_zoxide_picker(frame: &mut Frame, area: Rect, app: &App) {
    let Some(picker) = app.zoxide.as_ref() else {
        return;
    };
    if area.width == 0 || area.height == 0 {
        return;
    }

    let matches = app.zoxide_matches();
    let modal_width = area.width.saturating_sub(4).clamp(1, 80);
    let max_rows = (area.height as usize).saturating_sub(6);
    let rows = matches.len().min(MAX_ZOXIDE_ROWS).min(max_rows);
    let modal_height = (rows + 1 + 3).min(area.height as usize).max(1) as u16;
    let x = area.x + (area.width - modal_width) / 2;
    let y = area.y + (area.height - modal_height) / 2;
    let modal = Rect::new(x, y, modal_width, modal_height);

    frame.render_widget(Clear, modal);
    let block = Block::new()
        .borders(Borders::ALL)
        .title(" zoxide jump ")
        .border_style(Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD))
        .style(Style::new().bg(Color::Black));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let query = format!(" z> {}█", picker.query);
    frame.render_widget(
        Paragraph::new(truncate_label(&query, inner.width as usize))
            .style(Style::new().fg(Color::LightYellow)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    if inner.height < 3 {
        return;
    }

    let list_height = (inner.height - 2) as usize;
    if matches.is_empty() {
        frame.render_widget(
            Paragraph::new(" (no matches)").style(Style::new().fg(Color::Gray)),
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
        );
    } else {
        let scroll = picker
            .selected
            .saturating_sub(list_height.saturating_sub(1));
        for (offset, entry) in matches.iter().skip(scroll).take(list_height).enumerate() {
            let selected = scroll + offset == picker.selected;
            let marker = if selected { ">" } else { " " };
            let line = truncate_label(&format!("{marker} {}", entry.label), inner.width as usize);
            let style = if selected {
                Style::new()
                    .fg(Color::White)
                    .bg(Color::Blue)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::White)
            };
            frame.render_widget(
                Paragraph::new(line).style(style),
                Rect::new(inner.x, inner.y + 1 + offset as u16, inner.width, 1),
            );
        }
    }

    let hint = " Enter jump  Esc cancel  ↑/↓ choose";
    frame.render_widget(
        Paragraph::new(truncate_label(hint, inner.width as usize))
            .style(Style::new().fg(Color::Gray)),
        Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1),
    );
}

fn draw_help(frame: &mut Frame, area: Rect, app: &App) {
    if !app.help || area.width == 0 || area.height == 0 {
        return;
    }

    let lines = help_lines(&app.keymap);
    let modal_width = area.width.saturating_sub(4).clamp(1, 72);
    let modal_height = ((lines.len() + 2).min(area.height as usize)).max(1) as u16;
    if modal_height < 3 || modal_width < 4 {
        return;
    }
    let x = area.x + (area.width - modal_width) / 2;
    let y = area.y + (area.height - modal_height) / 2;
    let modal = Rect::new(x, y, modal_width, modal_height);

    frame.render_widget(Clear, modal);
    let block = Block::new()
        .borders(Borders::ALL)
        .title(" help ")
        .border_style(Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .style(Style::new().bg(Color::Black));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let text = lines
        .iter()
        .map(|line| truncate_label(line, inner.width as usize))
        .collect::<Vec<_>>()
        .join("\n");
    frame.render_widget(
        Paragraph::new(text).style(Style::new().fg(Color::White)),
        inner,
    );
}

/// Help text derived from the active keymap, so rebinding is always reflected.
pub fn help_lines(keymap: &Keymap) -> Vec<String> {
    let mut lines = vec![" Navigation and actions".to_string(), String::new()];
    for (action, label) in HELP_ACTIONS {
        let keys: Vec<String> = keymap
            .keys_for(action)
            .iter()
            .map(|code| key_label(*code))
            .collect();
        let keys = if keys.is_empty() {
            "(unbound)".to_string()
        } else {
            keys.join(", ")
        };
        lines.push(format!("  {label:<20} {keys}"));
    }
    lines.push(String::new());
    lines.push(" Fixed keys".to_string());
    lines.push(format!("  {:<20} {}", "quit", "q, Esc"));
    lines.push(format!("  {:<20} {}", "quit and cd", "Q"));
    lines.push(format!("  {:<20} {}", "confirm delete", "y"));
    lines.push(format!("  {:<20} {}", "filter list", "/"));
    lines.push(format!("  {:<20} {}", "toggle help", "?"));
    lines.push(String::new());
    lines.push(" zoxide picker: type to filter, ↑/↓ choose, Enter jump, Esc cancel".to_string());
    lines
}

fn draw_delete_modal(frame: &mut Frame, area: Rect, details: &DeleteDetails) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let modal_width = area.width.saturating_sub(4).clamp(1, 72);
    let path_text = details.path.display().to_string();
    let inner_width = modal_width.saturating_sub(2).max(1) as usize;
    let path_lines = path_text.chars().count().max(1).div_ceil(inner_width);
    let desired_height = 6usize.saturating_add(path_lines);
    let modal_height = (desired_height.min(area.height as usize)).max(1) as u16;
    let x = area.x + (area.width - modal_width) / 2;
    let y = area.y + (area.height - modal_height) / 2;
    let modal = Rect::new(x, y, modal_width, modal_height);

    frame.render_widget(Clear, modal);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(
            Style::new()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )
        .style(Style::new().bg(Color::Black));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let kind = if details.is_dir { "directory" } else { "file" };
    let text = format!(
        "Delete this {}?\n{}\n{}\n\ny confirm   n / Esc cancel",
        kind,
        path_text,
        format_size(details.size)
    );
    frame.render_widget(
        Paragraph::new(text)
            .style(Style::new().fg(Color::White))
            .wrap(Wrap { trim: false }),
        inner,
    );
}

pub fn draw_scan_progress(frame: &mut Frame, path: &Path, progress: ScanProgress) {
    let area = frame.area();
    if area.width == 0 || area.height == 0 {
        return;
    }
    frame.render_widget(Clear, area);
    let text = format!(
        "Scanning {}\n\n{} items scanned\n{} entries unreadable",
        path.display(),
        progress.items,
        progress.unreadable
    );
    let style = Style::new().fg(Color::White);
    frame.render_widget(
        Paragraph::new(text)
            .alignment(Alignment::Center)
            .style(style),
        Rect::new(
            area.x,
            area.y + area.height / 3,
            area.width,
            area.height / 3,
        ),
    );
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let exponent = ((bytes as f64).log(1024.0).floor() as usize).min(UNITS.len() - 1);
    let value = bytes as f64 / 1024f64.powi(exponent as i32);
    format!("{value:.1} {}", UNITS[exponent])
}

pub fn truncate_label(label: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let count = label.chars().count();
    if count <= width {
        return label.to_string();
    }
    if width == 1 {
        return "…".to_string();
    }
    let mut result: String = label.chars().take(width - 1).collect();
    result.push('…');
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Action;
    use crate::tree::Tree;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn formats_human_readable_sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KiB");
        assert_eq!(format_size(1536), "1.5 KiB");
        assert_eq!(format_size(1024 * 1024), "1.0 MiB");
        assert_eq!(format_size(5 * 1024 * 1024 * 1024), "5.0 GiB");
    }

    #[test]
    fn truncates_labels_with_ellipsis_when_needed() {
        assert_eq!(truncate_label("short", 10), "short");
        assert_eq!(truncate_label("abcdef", 4), "abc…");
        assert_eq!(truncate_label("abcdef", 1), "…");
        assert_eq!(truncate_label("abcdef", 0), "");
    }

    #[test]
    fn draws_header_status_bars_and_rows() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("big.bin"), 200 * 1024, false);
        tree.add_child(0, OsString::from("small.bin"), 100 * 1024, false);
        tree.nodes[0].size = 300 * 1024;
        let app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        terminal
            .draw(|frame| draw(frame, &app))
            .expect("draw should succeed");

        let text = buffer_text(&terminal);
        assert!(text.contains("/tmp/diskx-ui-test"));
        assert!(text.contains("300.0 KiB"));
        assert!(text.contains("big.bin"));
        assert!(text.contains("small.bin"));
        assert!(text.contains('█'));
        assert!(text.contains('░'));
        assert!(text.contains("66.7% of current"));
    }

    #[test]
    fn help_pane_lists_configured_keys() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("file.bin"), 1024, false);
        tree.nodes[0].size = 1024;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        let mut bindings = crate::input::default_bindings();
        bindings.retain(|(_, action)| *action != Action::Enter);
        bindings.push((crossterm::event::KeyCode::Enter, Action::Enter));
        bindings.push((crossterm::event::KeyCode::Char('e'), Action::Enter));
        app.keymap = Keymap::new(bindings);
        app.help = true;

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains("help"));
        assert!(text.contains("enter directory"));
        assert!(text.contains("Enter, e"), "{text}");
        assert!(text.contains("toggle help"));
    }

    #[test]
    fn closing_help_leaves_no_artifacts() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("file.bin"), 1024, false);
        tree.nodes[0].size = 1024;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        app.help = true;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert!(buffer_text(&terminal).contains("toggle help"));

        app.help = false;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let text = buffer_text(&terminal);
        assert!(!text.contains("toggle help"), "{text}");
        assert!(!text.contains("Navigation and actions"), "{text}");
    }

    #[test]
    fn draws_recursively_expanded_tree_connectors() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let sub = tree.add_child(0, OsString::from("sub"), 200 * 1024, true);
        let inner = tree.add_child(sub, OsString::from("inner"), 120 * 1024, true);
        tree.add_child(inner, OsString::from("deep.bin"), 120 * 1024, false);
        tree.add_child(sub, OsString::from("child.bin"), 50 * 1024, false);
        tree.add_child(sub, OsString::from("other.bin"), 30 * 1024, false);
        tree.add_child(0, OsString::from("top.bin"), 100 * 1024, false);
        tree.nodes[0].size = 300 * 1024;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        app.handle_action(Action::Expand);
        app.handle_action(Action::SelectNext);
        app.handle_action(Action::Expand);

        let backend = TestBackend::new(90, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains(&format!("▾ {ICON_FOLDER_OPEN} sub/")));
        assert!(text.contains("├─ ▾"));
        assert!(text.contains("inner/"));
        assert!(text.contains("    └─"));
        assert!(text.contains("deep.bin"));
        assert!(text.contains("├─"));
        assert!(text.contains("child.bin"));
        assert!(text.contains("other.bin"));
        assert!(text.contains("top.bin"));
        assert!(text.contains(ICON_FOLDER_OPEN));
        assert!(text.contains(ICON_BINARY));
    }

    #[test]
    fn picks_icons_by_type_case_insensitively() {
        assert_eq!(icon_for("src", true, false), ICON_FOLDER);
        assert_eq!(icon_for("src", true, true), ICON_FOLDER_OPEN);
        assert_eq!(icon_for("main.rs", false, false), ICON_RUST);
        assert_eq!(icon_for("README.md", false, false), ICON_MARKDOWN);
        assert_eq!(icon_for("PHOTO.PNG", false, false), ICON_IMAGE);
        assert_eq!(icon_for("archive.tar.gz", false, false), ICON_ARCHIVE);
        assert_eq!(icon_for("Cargo.toml", false, false), ICON_RUST);
        assert_eq!(icon_for(".gitignore", false, false), ICON_GIT);
        assert_eq!(icon_for("LICENSE", false, false), ICON_TEXT);
        assert_eq!(icon_for("mystery.xyz", false, false), ICON_FILE);
        assert_eq!(icon_for("no-extension", false, false), ICON_FILE);
    }

    #[test]
    fn draws_filter_prompt_and_applied_query() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("big.bin"), 1024, false);
        tree.nodes[0].size = 1024;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        app.filtering = true;
        app.filter_query = "big".to_string();

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains("/big"));
        assert!(text.contains("Enter keep"));
        assert!(text.contains("Esc clear"));
    }

    #[test]
    fn draws_delete_modal() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("deleted.bin"), 100 * 1024, false);
        tree.add_child(0, OsString::from("kept.bin"), 200 * 1024, false);
        tree.nodes[0].size = 300 * 1024;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        app.handle_action(Action::SelectFirst);
        app.handle_action(Action::Delete);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains("Delete this file?"));
        assert!(text.contains("y confirm"));
        assert!(text.contains("/tmp/diskx-ui-test/kept.bin"));
    }

    #[test]
    fn scrolls_to_keep_selected_row_visible() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let mut total = 0;
        for index in (0..12).rev() {
            let size = (index + 1) * 1024;
            total += size;
            tree.add_child(0, OsString::from(format!("item-{index:02}")), size, false);
        }
        tree.nodes[0].size = total;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        app.handle_action(Action::SelectLast);

        let backend = TestBackend::new(60, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains("item-00"));
        assert!(!text.contains("item-11"));
    }

    #[test]
    fn draws_empty_directory_message() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        let backend = TestBackend::new(60, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert!(buffer_text(&terminal).contains("(empty directory)"));
    }

    #[test]
    fn draws_zoxide_picker_with_query_and_filtered_matches() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let projects = tree.add_child(0, OsString::from("projects"), 100, true);
        tree.add_child(projects, OsString::from("alpha"), 60, true);
        tree.add_child(projects, OsString::from("beta"), 40, true);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"));
        app.open_zoxide_picker_with(vec![
            PathBuf::from("/tmp/diskx-ui-test/projects/alpha"),
            PathBuf::from("/tmp/diskx-ui-test/projects/beta"),
        ]);
        app.handle_action(Action::ZoxideChar('b'));

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let text = buffer_text(&terminal);
        assert!(text.contains("zoxide jump"));
        assert!(text.contains("z> b"));
        assert!(text.contains("/projects/beta"));
        assert!(!text.contains("/projects/alpha"));
        assert!(text.contains("Enter jump"));
    }

    #[test]
    fn draws_scan_progress() {
        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let progress = ScanProgress {
            items: 42,
            unreadable: 2,
        };
        terminal
            .draw(|frame| draw_scan_progress(frame, Path::new("/tmp/scan"), progress))
            .unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("Scanning /tmp/scan"));
        assert!(text.contains("42 items scanned"));
        assert!(text.contains("2 entries unreadable"));
    }
}

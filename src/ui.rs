use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::{App, DeleteDetails};
use crate::layout::LayoutKey;
use crate::scan::ScanProgress;

pub const HEADER_HEIGHT: u16 = 1;
pub const FOOTER_HEIGHT: u16 = 2;
const DEPTH_COLORS: [Color; 6] = [
    Color::Cyan,
    Color::Green,
    Color::Yellow,
    Color::Magenta,
    Color::Blue,
    Color::LightRed,
];

pub fn body_size(width: u16, height: u16) -> (u16, u16) {
    let chrome = HEADER_HEIGHT.saturating_add(FOOTER_HEIGHT);
    (width, height.saturating_sub(chrome))
}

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
    let (header_area, body_area, footer_area) = split_areas(area);

    draw_header(frame, header_area, app);
    draw_blocks(frame, body_area, app);
    draw_footer(frame, footer_area, app);

    if let Some(details) = app.prompt_details() {
        draw_delete_modal(frame, area, &details);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let path = app.current_path();
    let mut text = format!(" {}  {}", path.display(), format_size(app.current_total()));
    if app.viewing_small_group() {
        text.push_str("  [small items]");
    }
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
    let (status_text, status_style) = if let Some(notice) = &app.notice {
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
    if app.tree.unreadable > 0 {
        status_text.push_str(&format!("  |  {} entries unreadable", app.tree.unreadable));
    }
    frame.render_widget(Paragraph::new(status_text).style(status_style), status_area);

    if area.height >= 2 {
        let hint_area = Rect::new(area.x, area.y + 1, area.width, 1);
        let hint = " h/j/k/l move  Enter drill  Backspace up  g/G large/small  d delete  r refresh  Q quit+cd  q quit";
        frame.render_widget(
            Paragraph::new(hint).style(Style::new().fg(Color::Gray)),
            hint_area,
        );
    }
}

fn draw_blocks(frame: &mut Frame, body: Rect, app: &App) {
    if body.width == 0 || body.height == 0 {
        return;
    }
    let selected = app.current_view().selected;
    for (index, placed) in app.current_view().placements.iter().enumerate() {
        let rect = Rect::new(
            body.x.saturating_add(placed.rect.x),
            body.y.saturating_add(placed.rect.y),
            placed.rect.w.min(body.width),
            placed.rect.h.min(body.height),
        );
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        if !app.key_is_active(&placed.key) {
            draw_deleted_gap(frame, rect);
            continue;
        }
        draw_block(frame, rect, app, &placed.key, selected == Some(index));
    }
}

fn draw_deleted_gap(frame: &mut Frame, rect: Rect) {
    let style = Style::new().fg(Color::DarkGray);
    let buffer = frame.buffer_mut();
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            buffer[(x, y)].set_symbol("░").set_style(style);
        }
    }
}

fn draw_block(frame: &mut Frame, rect: Rect, app: &App, key: &LayoutKey, selected: bool) {
    let depth = app.key_depth(key);
    let depth_color = DEPTH_COLORS[depth % DEPTH_COLORS.len()];
    let border_style = if selected {
        Style::new()
            .fg(Color::White)
            .bg(Color::Blue)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(depth_color)
    };

    if rect.width < 2 || rect.height < 2 {
        let style = if selected {
            Style::new().bg(Color::Blue)
        } else {
            Style::new().fg(depth_color)
        };
        frame.render_widget(Paragraph::new("").style(style), rect);
        return;
    }

    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(border_style);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let label = app.key_label(key);
    let size = format_size(app.key_size(key));
    let style = Style::new().fg(if selected {
        Color::LightYellow
    } else {
        Color::White
    });

    if inner.height >= 2 {
        let text = format!(
            "{}\n{}",
            truncate_label(&label, inner.width as usize),
            truncate_label(&size, inner.width as usize)
        );
        frame.render_widget(Paragraph::new(text).style(style), inner);
    } else {
        let text = truncate_label(&label, inner.width as usize);
        frame.render_widget(Paragraph::new(text).style(style), inner);
    }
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
    fn draws_header_status_and_blocks() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("big.bin"), 200 * 1024, false);
        tree.add_child(0, OsString::from("small.bin"), 100 * 1024, false);
        tree.nodes[0].size = 300 * 1024;
        let app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"), 80, 21);
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        terminal
            .draw(|frame| draw(frame, &app))
            .expect("draw should succeed");

        let text = buffer_text(&terminal);
        assert!(text.contains("/tmp/diskx-ui-test"));
        assert!(text.contains("200.0 KiB"));
        assert!(text.contains("big.bin"));
        assert!(text.contains("small.bin"));
        assert!(text.contains("h/j/k/l move"));
    }

    #[test]
    fn draws_delete_modal_and_hatched_deleted_gap() {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree.add_child(0, OsString::from("deleted.bin"), 100 * 1024, false);
        tree.add_child(0, OsString::from("kept.bin"), 200 * 1024, false);
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-ui-test"), 80, 22);
        app.tree.nodes[1].deleted = true;
        app.handle_action(Action::SelectLargest);
        app.handle_action(Action::Delete);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| draw(frame, &app))
            .expect("draw should succeed");

        let text = buffer_text(&terminal);
        assert!(text.contains("Delete this file?"));
        assert!(text.contains("y confirm"));
        assert!(text.contains('░'));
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

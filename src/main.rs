mod app;
mod config;
mod input;
mod scan;
mod tree;
mod ui;
mod zoxide;

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use crossterm::event::{self, Event};
use ratatui::DefaultTerminal;

use crate::app::{App, Outcome};
use crate::input::Mode;

#[derive(Debug, Parser)]
#[command(
    name = "diskx",
    version,
    about = "Keyboard-driven TUI disk usage analyzer"
)]
struct Cli {
    /// Directory to scan
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Write the current directory to FILE when quitting with Q
    #[arg(long = "cwd-file", value_name = "FILE")]
    cwd_file: Option<PathBuf>,

    /// Config file to read (default: ~/.config/diskx/config.toml)
    #[arg(long = "config", value_name = "FILE")]
    config: Option<PathBuf>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let loaded = config::load_or_init(cli.config);
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, cli.path, cli.cwd_file, loaded);
    ratatui::restore();
    result
}

fn run(
    terminal: &mut DefaultTerminal,
    root_path: PathBuf,
    cwd_file: Option<PathBuf>,
    loaded: config::ConfigLoad,
) -> Result<()> {
    let config::ConfigLoad { keymap, notice } = loaded;
    let mut app = scan_app(terminal, root_path)?;
    app.notice = notice;
    app.keymap = keymap;

    loop {
        terminal.draw(|frame| ui::draw(frame, &app))?;

        if let Event::Key(key) = event::read()? {
            let mode = if app.help {
                Mode::Help
            } else if app.filtering {
                Mode::Filter
            } else if app.zoxide.is_some() {
                Mode::ZoxideInput
            } else if app.prompt.is_some() {
                Mode::DeleteConfirm
            } else {
                Mode::Normal
            };
            let Some(action) = input::map_key(key, mode, &app.keymap) else {
                continue;
            };
            match app.handle_action(action) {
                Outcome::Continue => {}
                Outcome::Quit => return Ok(()),
                Outcome::QuitCd => {
                    if let Some(cwd_file) = cwd_file.as_deref() {
                        let target = app.current_path();
                        write_cwd_file(cwd_file, &target)?;
                    }
                    return Ok(());
                }
                Outcome::Rescan { path, select } => match scan_app(terminal, path.clone()) {
                    Ok(mut next) => {
                        next.keymap = app.keymap.clone();
                        if let Some(select) = select {
                            next.select_path(&select);
                        }
                        app = next;
                    }
                    Err(error) => {
                        app.notice = Some(format!("Cannot open {}: {error:#}", path.display()));
                    }
                },
            }
        }
    }
}

fn scan_app(terminal: &mut DefaultTerminal, root_path: PathBuf) -> Result<App> {
    let root_path = fs::canonicalize(&root_path)
        .with_context(|| format!("cannot open {}", root_path.display()))?;
    let mut last_draw: Option<Instant> = None;
    let mut draw_error: Option<anyhow::Error> = None;
    let tree = scan::scan_with_progress(&root_path, |progress| {
        if draw_error.is_some() {
            return;
        }
        let should_draw = last_draw.is_none_or(|at| at.elapsed() >= Duration::from_millis(100));
        if !should_draw {
            return;
        }
        last_draw = Some(Instant::now());
        if let Err(error) = terminal.draw(|frame| {
            ui::draw_scan_progress(frame, &root_path, progress);
        }) {
            draw_error = Some(error.into());
        }
    })?;
    if let Some(error) = draw_error {
        return Err(error);
    }
    Ok(App::new(tree, root_path))
}

fn write_cwd_file(file: &Path, directory: &Path) -> Result<()> {
    fs::write(file, directory.as_os_str().as_bytes())
        .with_context(|| format!("failed to write cwd file {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_cwd_file_without_newline_or_extra_output() {
        let temp = tempdir().unwrap();
        let cwd_file = temp.path().join("cwd");
        let directory = temp.path().join("some dir");

        write_cwd_file(&cwd_file, &directory).unwrap();

        let contents = fs::read(&cwd_file).unwrap();
        assert_eq!(contents, directory.as_os_str().as_bytes());
        assert!(!contents.ends_with(b"\n"));
    }

    #[test]
    fn cli_defaults_path_to_current_directory() {
        let cli = Cli::try_parse_from(["diskx"]).unwrap();
        assert_eq!(cli.path, PathBuf::from("."));
        assert_eq!(cli.cwd_file, None);
        assert_eq!(cli.config, None);

        let cli = Cli::try_parse_from([
            "diskx",
            "/tmp",
            "--cwd-file",
            "/tmp/cwd",
            "--config",
            "/tmp/config.toml",
        ])
        .unwrap();
        assert_eq!(cli.path, PathBuf::from("/tmp"));
        assert_eq!(cli.cwd_file, Some(PathBuf::from("/tmp/cwd")));
        assert_eq!(cli.config, Some(PathBuf::from("/tmp/config.toml")));
    }
}

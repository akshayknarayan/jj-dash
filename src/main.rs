mod app;
mod jj;
mod ui;
mod watcher;

use anyhow::{Context, Result};
use app::App;
use clap::Parser;
use crossterm::event::{self, Event as CEvent, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

/// A terminal dashboard for the `jj` VCS: live-updating `jj log` + `jj status`.
#[derive(Parser)]
struct Cli {
    /// Path to the jj repository (or a subdirectory of one).
    #[arg(default_value = ".")]
    repo_path: PathBuf,
}

enum Event {
    Key(crossterm::event::KeyEvent),
    FsChange,
    Tick,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let repo_path = cli
        .repo_path
        .canonicalize()
        .with_context(|| format!("no such path: {}", cli.repo_path.display()))?;

    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run(&mut terminal, repo_path);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    repo_path: PathBuf,
) -> Result<()> {
    let (tx, rx) = mpsc::channel::<Event>();

    let fs_tx = tx.clone();
    let _debouncer = watcher::watch(&repo_path, move || {
        let _ = fs_tx.send(Event::FsChange);
    })?;

    let input_tx = tx.clone();
    std::thread::spawn(move || loop {
        match event::poll(Duration::from_millis(250)) {
            Ok(true) => match event::read() {
                Ok(CEvent::Key(key)) if key.kind == KeyEventKind::Press => {
                    if input_tx.send(Event::Key(key)).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            },
            Ok(false) => {
                if input_tx.send(Event::Tick).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    });

    let mut app = App::new(repo_path);
    app.refresh();
    terminal.draw(|f| ui::draw(f, &app))?;

    while let Ok(event) = rx.recv() {
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Tab => app.toggle_focus(),
                KeyCode::Char('r') => app.refresh(),
                KeyCode::Char('j') | KeyCode::Down => app.scroll_down(1),
                KeyCode::Char('k') | KeyCode::Up => app.scroll_up(1),
                KeyCode::PageDown | KeyCode::Char('d') => app.scroll_down(15),
                KeyCode::PageUp | KeyCode::Char('u') => app.scroll_up(15),
                _ => {}
            },
            Event::FsChange => app.request_refresh(),
            Event::Tick => app.flush_pending_refresh(),
        }

        terminal.draw(|f| ui::draw(f, &app))?;
    }

    Ok(())
}

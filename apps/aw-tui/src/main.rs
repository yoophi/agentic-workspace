mod data;
mod project;
mod view;

use std::{
    env,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    time::Duration,
};

use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
use futures_util::StreamExt;
use ratatui::DefaultTerminal;
use tokio::time::{interval, MissedTickBehavior};
use view::View;

const USAGE: &str = "Usage: aw-tui --descriptor <server.json>";

#[tokio::main]
async fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let descriptor = match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        [flag, path] if flag == "--descriptor" => PathBuf::from(path),
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE)),
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("aw-tui requires an interactive terminal"));
    }
    let result = match ratatui::try_init() {
        Ok(mut terminal) => run(&mut terminal, &descriptor).await,
        Err(error) => Err(error),
    };
    let restored = ratatui::try_restore();
    result.and(restored)
}

async fn run(terminal: &mut DefaultTerminal, descriptor: &Path) -> io::Result<()> {
    let mut view = View::default();
    let mut input = EventStream::new();
    let mut refresh = interval(Duration::from_secs(5));
    refresh.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut pending = None;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let shutdown = terminate.recv();
    #[cfg(not(unix))]
    let shutdown = std::future::pending::<()>();
    tokio::pin!(shutdown);
    loop {
        terminal.draw(|frame| view.draw(frame, pending.is_some()))?;
        tokio::select! {
            _ = &mut shutdown => break,
            result = &mut interrupt => { result?; break; }
            _ = refresh.tick(), if pending.is_none() => pending = Some(Box::pin(data::load(descriptor))),
            result = async { pending.as_mut().unwrap().await }, if pending.is_some() => {
                view.update(result);
                pending = None;
                refresh.reset();
            }
            event = input.next() => match event.transpose()? {
                None => break,
                Some(Event::Key(key)) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Esc if view.back() => {},
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Enter | KeyCode::Char('o') => view.open_project(),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Tab => view.switch(1),
                    KeyCode::BackTab => view.switch(-1),
                    KeyCode::Down | KeyCode::Char('j') => view.move_by(1),
                    KeyCode::Up | KeyCode::Char('k') => view.move_by(-1),
                    KeyCode::Char('r') if pending.is_none() => pending = Some(Box::pin(data::load(descriptor))),
                    _ => {}
                },
                _ => {}
            }
        }
    }
    Ok(())
}

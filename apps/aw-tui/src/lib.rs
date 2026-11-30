mod chat;
mod data;
mod launch;
mod project;
mod prompt;
mod transcript;
mod view;

use std::{
    ffi::OsString,
    io::{self, IsTerminal},
    path::Path,
    time::Duration,
};

use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
use futures_util::{stream, StreamExt};
use ratatui::DefaultTerminal;
use tokio::time::{interval, MissedTickBehavior};
use view::View;
use workbench_client::infrastructure::session::{RunAddress, SessionClient};

pub async fn launch(args: impl Iterator<Item = OsString>) -> io::Result<()> {
    let Some(options) = launch::Options::parse(args)? else {
        return Ok(());
    };
    let descriptor = options.descriptor;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("aw-tui requires an interactive terminal"));
    }
    let prepared = match options.direct {
        Some(direct) => Some(direct.prepare(&descriptor).await?),
        None => None,
    };
    let result = match ratatui::try_init() {
        Ok(mut terminal) => {
            run(
                &mut terminal,
                &descriptor,
                prepared.map(launch::Prepared::start),
            )
            .await
        }
        Err(error) => Err(error),
    };
    let paste_restored = crossterm::execute!(io::stdout(), crossterm::event::DisableBracketedPaste);
    let restored = ratatui::try_restore();
    result.and(paste_restored).and(restored)
}

async fn run(
    terminal: &mut DefaultTerminal,
    descriptor: &Path,
    active: Option<chat::Chat>,
) -> io::Result<()> {
    let mut sessions = OpenSessions {
        active,
        opened: Vec::new(),
    };
    let result = interact(terminal, descriptor, &mut sessions).await;
    let cleanup = sessions.shutdown().await;
    match (result, cleanup) {
        (Err(ui), Err(close)) => Err(io::Error::other(format!("{ui}; {close}"))),
        (ui, close) => ui.and(close),
    }
}

#[derive(Default)]
struct OpenSessions {
    active: Option<chat::Chat>,
    opened: Vec<(SessionClient, RunAddress)>,
}

impl OpenSessions {
    async fn leave_chat(&mut self) -> io::Result<()> {
        if let Some(chat) = self.active.take() {
            if let Some((client, run)) = chat.into_open_run().await? {
                if !self
                    .opened
                    .iter()
                    .any(|(c, r)| r == &run && c.same_server(&client))
                {
                    self.opened.push((client, run));
                }
            }
        }
        Ok(())
    }

    async fn shutdown(mut self) -> io::Result<()> {
        let mut errors = Vec::new();
        if let Err(error) = self.leave_chat().await {
            errors.push(error.to_string());
        }
        let mut closes = stream::iter(self.opened)
            .map(|(client, run)| async move {
                client
                    .cancel(&run)
                    .await
                    .map_err(|e| format!("{}: {e}", run.run_id))
            })
            .buffer_unordered(4);
        while let Some(result) = closes.next().await {
            if let Err(error) = result {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Session cleanup failed: {}",
                errors.join(", ")
            )))
        }
    }
}

async fn interact(
    terminal: &mut DefaultTerminal,
    descriptor: &Path,
    sessions: &mut OpenSessions,
) -> io::Result<()> {
    crossterm::execute!(io::stdout(), crossterm::event::EnableBracketedPaste)?;
    let mut tick = interval(Duration::from_millis(100));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut view = View::default();
    let mut expanded_tools = false;
    let mut input = EventStream::new();
    let mut refresh = interval(Duration::from_secs(5));
    refresh.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut pending = None;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let mut hangup = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup())?;
    #[cfg(unix)]
    let shutdown = async {
        tokio::select! { _ = terminate.recv() => (), _ = hangup.recv() => () }
    };
    #[cfg(not(unix))]
    let shutdown = std::future::pending::<()>();
    tokio::pin!(shutdown);
    loop {
        terminal.draw(|frame| match &mut sessions.active {
            Some(screen) => screen.draw(frame, &view, expanded_tools),
            None => view.draw(frame, pending.is_some()),
        })?;
        tokio::select! {
            _ = tick.tick(), if sessions.active.is_some() => {
                if let Some(screen) = &mut sessions.active {
                    screen.tick();
                }
            }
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
                Some(Event::Key(key)) if key.kind == KeyEventKind::Press
                    && key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) => break,
                Some(Event::Paste(text)) => {
                    if let Some(screen) = &mut sessions.active { screen.paste(&text); }
                }
                Some(Event::Key(key)) if key.kind == KeyEventKind::Press && sessions.active.is_some() => {
                    if key.code == KeyCode::Char('t') && key.modifiers == KeyModifiers::CONTROL {
                        expanded_tools = !expanded_tools;
                    } else if let Some(screen) = &mut sessions.active {
                        match screen.key(key) {
                            chat::ChatAction::Stay => {}
                            chat::ChatAction::Back => {
                                sessions.leave_chat().await?;
                                refresh.reset_immediately();
                            }
                            chat::ChatAction::Exit => break,
                        }
                    }
                },
                Some(Event::Key(key)) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Esc if view.back() => {},
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Enter | KeyCode::Char('o') => {
                        sessions.active = view.selected_chat().or_else(|| view.session_picker(chat::Chat::saved));
                        if sessions.active.is_none() { view.open_project(); }
                    }
                    KeyCode::Char('n') => sessions.active = view.session_picker(chat::Chat::fresh),
                    KeyCode::Char('s') => sessions.active = view.session_picker(chat::Chat::saved),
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

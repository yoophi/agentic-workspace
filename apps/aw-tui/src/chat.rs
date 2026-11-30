use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use tokio::task::JoinSet;
pub use workbench_client::infrastructure::session::RunAddress;
use workbench_client::{
    infrastructure::session::{ModelSelection, SessionClient, SessionStart},
    ports::ClientError,
};
use workbench_protocol::{
    events::run::{LifecycleStatusDto, PermissionOptionDto, RunEventDto},
    operations::{
        agent::{AgentDescriptorDto, ProviderSessionDto},
        run::{RunReplayDto, RunReplayEventDto},
    },
    IdempotencyKey,
};

use crate::view::display;

const SENDING: &str = "Sending…";

type Result<T> = std::result::Result<T, ClientError>;

enum Update {
    Sessions(&'static str, Result<Vec<ProviderSessionDto>>),
    Agents(Result<Vec<AgentDescriptorDto>>),
    Started(Result<RunAddress>),
    Replay(Result<RunReplayDto>),
    Sent(String, Result<()>),
    Answered(Result<()>),
}

struct Picker {
    cwd: String,
    bench: Option<String>,
    bench_key: IdempotencyKey,
    start_keys: HashMap<(String, Option<String>), IdempotencyKey>,
    sessions: Vec<ProviderSessionDto>,
    agents: Option<Vec<AgentDescriptorDto>>,
    pending: usize,
    errors: Vec<String>,
    state: ListState,
}

struct Permission {
    id: String,
    title: String,
    options: Vec<PermissionOptionDto>,
}

pub enum ChatAction {
    Stay,
    Back,
    Exit,
}

pub struct Chat {
    client: SessionClient,
    jobs: JoinSet<Update>,
    picker: Option<Picker>,
    run: Option<RunAddress>,
    provider: Option<String>,
    ready: bool,
    terminal: bool,
    writing: bool,
    reading: bool,
    sequence: u64,
    retained: VecDeque<RunReplayEventDto>,
    next_read: Instant,
    history: crate::transcript::Transcript,
    speaker: Option<&'static str>,
    draft: crate::prompt::Draft,
    reading_history: Option<crate::transcript::Transcript>,
    last_submission: Option<(String, IdempotencyKey)>,
    offset: usize,
    status: String,
    read_error: Option<String>,
    permissions: VecDeque<Permission>,
    choosing: bool,
}

fn message(error: ClientError) -> String {
    match error {
        ClientError::Fault(fault) => display(&fault.message),
        other => other.to_string(),
    }
}

impl Chat {
    fn new(client: SessionClient) -> Self {
        Self {
            client,
            jobs: JoinSet::new(),
            picker: None,
            run: None,
            provider: None,
            ready: false,
            terminal: false,
            writing: false,
            reading: false,
            sequence: 0,
            retained: VecDeque::new(),
            next_read: Instant::now(),
            history: Default::default(),
            speaker: None,
            draft: Default::default(),
            reading_history: None,
            last_submission: None,
            offset: 0,
            status: String::new(),
            read_error: None,
            permissions: VecDeque::new(),
            choosing: false,
        }
    }

    pub async fn into_open_run(mut self) -> std::io::Result<Option<(SessionClient, RunAddress)>> {
        // A create request can already be applied when the user quits the picker.
        if self.run.is_none() && self.writing {
            while let Some(update) = self.jobs.join_next().await {
                if let Update::Started(result) = update.map_err(std::io::Error::other)? {
                    self.run = Some(result.map_err(|e| std::io::Error::other(message(e)))?);
                    break;
                }
            }
        }
        Ok(self
            .run
            .filter(|_| !self.terminal)
            .map(|run| (self.client, run)))
    }

    pub fn direct(
        client: SessionClient,
        cwd: String,
        bench: String,
        agent: String,
        saved: Option<ProviderSessionDto>,
        model: ModelSelection,
    ) -> Self {
        let mut chat = Self::new(client.clone());
        chat.provider = Some(agent.clone());
        chat.writing = true;
        chat.status = format!("Opening {agent} in {}", display(&cwd));
        chat.jobs.spawn(async move {
            let start = saved
                .as_ref()
                .map_or(SessionStart::Fresh(&agent), SessionStart::Resume);
            Update::Started(
                client
                    .start(
                        &cwd,
                        Some(bench),
                        start,
                        &model,
                        IdempotencyKey::random(),
                        IdempotencyKey::random(),
                    )
                    .await,
            )
        });
        chat
    }

    pub fn attach(client: SessionClient, run: RunAddress) -> Self {
        let mut chat = Self::new(client);
        chat.run = Some(run);
        chat.status = "Loading conversation…".into();
        chat
    }

    fn with_picker(
        client: SessionClient,
        cwd: String,
        bench: Option<String>,
        agents: Option<Vec<AgentDescriptorDto>>,
        pending: usize,
    ) -> Self {
        let mut chat = Self::new(client);
        chat.picker = Some(Picker {
            cwd,
            bench,
            agents,
            pending,
            bench_key: IdempotencyKey::random(),
            start_keys: HashMap::new(),
            sessions: vec![],
            errors: vec![],
            state: ListState::default(),
        });
        chat
    }

    pub fn fresh(client: SessionClient, cwd: String, bench: Option<String>) -> Self {
        let mut chat = Self::with_picker(client.clone(), cwd, bench, Some(vec![]), 1);
        chat.status = "Loading agents…".into();
        chat.jobs
            .spawn(async move { Update::Agents(client.agents().await) });
        chat
    }

    pub fn saved(client: SessionClient, cwd: String, bench: Option<String>) -> Self {
        let providers = ["codex", "claude-code", "kiro-cli", "pi-coding-agent"];
        let mut chat = Self::with_picker(client, cwd.clone(), bench, None, providers.len());
        chat.status = "Loading saved sessions…".into();
        for provider in providers {
            let client = chat.client.clone();
            let cwd = cwd.clone();
            chat.jobs.spawn(async move {
                Update::Sessions(provider, client.saved(provider, &cwd).await)
            });
        }
        chat
    }

    pub fn tick(&mut self) {
        while let Some(done) = self.jobs.try_join_next() {
            let update = match done {
                Ok(update) => update,
                Err(_) => {
                    self.status = "Session task stopped".into();
                    self.writing = false;
                    self.reading = false;
                    continue;
                }
            };
            match update {
                Update::Sessions(provider, result) => {
                    if let Some(picker) = &mut self.picker {
                        picker.pending -= 1;
                        match result {
                            Ok(rows) => {
                                let selected = picker
                                    .state
                                    .selected()
                                    .and_then(|i| picker.sessions.get(i))
                                    .map(|s| (s.agent_id.clone(), s.id.clone()));
                                picker.sessions.extend(rows);
                                picker.sessions.sort_by(|a, b| {
                                    b.updated_at
                                        .cmp(&a.updated_at)
                                        .then_with(|| a.agent_id.cmp(&b.agent_id))
                                        .then_with(|| a.id.cmp(&b.id))
                                });
                                let index = selected
                                    .and_then(|(provider, id)| {
                                        picker
                                            .sessions
                                            .iter()
                                            .position(|s| s.agent_id == provider && s.id == id)
                                    })
                                    .unwrap_or(0);
                                picker
                                    .state
                                    .select((!picker.sessions.is_empty()).then_some(index));
                            }
                            Err(e) => picker.errors.push(format!("{provider}: {}", message(e))),
                        }
                        if picker.pending == 0 && !self.writing {
                            self.status = if !picker.errors.is_empty() {
                                picker.errors.join(" · ")
                            } else if picker.sessions.is_empty() {
                                "No saved sessions in this directory".into()
                            } else {
                                "Select a session to resume".into()
                            };
                        }
                    }
                }
                Update::Agents(result) => {
                    if let Some(picker) = &mut self.picker {
                        self.status = match result {
                            Ok(agents) if agents.is_empty() => {
                                "No agents configured on this server".into()
                            }
                            Ok(agents) => {
                                picker.agents = Some(agents);
                                picker.state.select(Some(0));
                                "Select an agent for the new session".into()
                            }
                            Err(error) => message(error),
                        };
                    }
                }
                Update::Started(result) => {
                    self.writing = false;
                    match result {
                        Ok(run) => {
                            self.picker = None;
                            self.run = Some(run);
                            self.status = "Waiting for session…".into();
                        }
                        Err(e) => self.status = message(e),
                    }
                }
                Update::Replay(result) => {
                    self.reading = false;
                    self.next_read = Instant::now()
                        + Duration::from_millis(if result.is_ok() { 500 } else { 2000 });
                    match result {
                        Ok(replay) => {
                            self.read_error = None;
                            self.apply(replay);
                        }
                        Err(e) => self.read_error = Some(message(e)),
                    }
                }
                Update::Sent(text, result) => {
                    self.writing = false;
                    if let Err(error) = result {
                        if matches!(&error, ClientError::Fault(f) if f.outcome==workbench_protocol::Outcome::NotApplied)
                        {
                            self.last_submission = None;
                        }
                        if self.draft.text().is_empty() {
                            self.draft.insert(&text);
                        }
                        self.status = format!(
                            "Send: {} · check transcript before resending",
                            message(error)
                        );
                    } else {
                        self.last_submission = None;
                    }
                    self.next_read = Instant::now();
                }
                Update::Answered(result) => {
                    self.writing = false;
                    self.status = match result {
                        Ok(()) => "Permission response sent".into(),
                        Err(e) => message(e),
                    };
                    self.next_read = Instant::now();
                }
            }
        }
        if let Some(run) = self.run.clone() {
            if !self.terminal && !self.reading && self.next_read <= Instant::now() {
                self.reading = true;
                let client = self.client.clone();
                let after = self.sequence;
                self.jobs
                    .spawn(async move { Update::Replay(client.replay(&run, after).await) });
            }
        }
    }

    fn chunk(&mut self, speaker: &'static str, text: &str) {
        self.history
            .chunk(speaker, text, self.speaker == Some(speaker));
        self.speaker = Some(speaker);
    }

    fn output(&mut self, label: &str, message: &str) {
        let clean: String = message
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        self.speaker = None;
        self.history.output(label, &clean);
    }

    fn apply(&mut self, replay: RunReplayDto) {
        if self
            .run
            .as_ref()
            .is_none_or(|run| run.run_id != replay.run_id)
        {
            return;
        }
        let mut events = replay.events;
        let gap = replay.gap_detected
            && events
                .first()
                .is_none_or(|row| row.sequence > self.sequence);
        if gap {
            self.retained.clear();
        }
        let mut rebuild = gap;
        if let Some(floor) = replay.first_retained_sequence {
            // Reproject complete records when expiry cuts through a merged message or tool.
            if self
                .retained
                .front()
                .is_some_and(|row| row.sequence < floor)
            {
                self.retained.retain(|row| row.sequence >= floor);
                rebuild = true;
            }
            self.retained.extend(
                events
                    .iter()
                    .filter(|row| {
                        row.run_id == replay.run_id
                            && row.sequence > self.sequence
                            && row.sequence >= floor
                    })
                    .cloned(),
            );
            if rebuild {
                events = self.retained.iter().cloned().collect();
            }
        }
        let selected_permission = if rebuild && self.choosing {
            self.permissions.front().map(|request| request.id.clone())
        } else {
            None
        };
        if rebuild {
            self.history.reset_at_gap();
            if gap {
                self.reading_history = None;
            }
            self.sequence = 0;
            self.speaker = None;
            self.permissions.clear();
            self.choosing = false;
            self.ready = true;
        }
        for item in events {
            if item.sequence <= self.sequence || item.run_id != replay.run_id {
                continue;
            }
            self.sequence = item.sequence;
            let Ok(event) = serde_json::from_value::<RunEventDto>(item.event) else {
                continue;
            };
            match event {
                RunEventDto::AgentMessage { text } => {
                    self.chunk("Agent", &text);
                }
                RunEventDto::Thought { text } => self.chunk("Thought", &text),
                RunEventDto::UserMessage { text } => {
                    self.history.chunk("You", &text, false);
                    self.speaker = None;
                }
                RunEventDto::Error { message } => {
                    self.history.end_run();
                    self.output("Error", &message);
                    self.status = auth_recovery(&message, self.provider.as_deref())
                        .unwrap_or("Agent error")
                        .into();
                }
                RunEventDto::Lifecycle { status, message } => {
                    self.speaker = None;
                    self.history.lifecycle(status, &message);
                    use LifecycleStatusDto::*;
                    match status {
                        SessionCreated | PromptCompleted => {
                            self.ready = true;
                            self.status = "Ready".into();
                            self.speaker = None;
                        }
                        PromptSent => {
                            self.ready = true;
                            self.status = "Agent responding…".into();
                            self.speaker = None;
                        }
                        _ => {}
                    }
                }
                RunEventDto::Permission {
                    permission_id,
                    title,
                    options,
                    requires_response,
                    selected,
                    input,
                } => {
                    self.speaker = None;
                    if !self.history.permission(
                        permission_id.clone(),
                        &title,
                        requires_response,
                        selected,
                        input,
                    ) {
                        continue;
                    }
                    let Some(id) = permission_id else {
                        continue;
                    };
                    self.permissions.retain(|p| p.id != id);
                    if requires_response {
                        self.permissions
                            .push_back(Permission { id, title, options });
                    } else {
                        self.choosing = false;
                    }
                }
                RunEventDto::Tool {
                    tool_call_id,
                    title,
                    status,
                    locations,
                    file_changes,
                    output,
                } => {
                    self.speaker = None;
                    let mut paths = locations;
                    for change in file_changes {
                        if !paths.contains(&change.path) {
                            paths.push(change.path);
                        }
                    }
                    self.history
                        .tool(tool_call_id, &title, &status, &paths, output);
                }
                RunEventDto::Terminal {
                    operation,
                    terminal_id,
                    message,
                } => {
                    let body = [terminal_id.as_deref(), Some(message.as_str())]
                        .into_iter()
                        .flatten()
                        .filter(|line| !line.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.output(&format!("Terminal · {}", display(&operation)), &body);
                }
                RunEventDto::Diagnostic { message } => self.output("ACP diagnostic", &message),
                RunEventDto::Plan { entries } => {
                    let steps = entries
                        .iter()
                        .map(|step| format!("{}: {}", step.status, step.content))
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.output("Plan", &steps);
                }
                RunEventDto::FileSystem { operation, path } => {
                    self.output(&format!("fs.{operation}"), &path);
                }
                RunEventDto::Raw { method, payload } => {
                    let metadata = ["", "/update", "/params/update", "/message/params/update"]
                        .iter()
                        .filter_map(|pointer| payload.pointer(pointer))
                        .any(|value| {
                            matches!(
                                value.get("sessionUpdate").and_then(|v| v.as_str()),
                                Some("session_info_update" | "available_commands_update")
                            )
                        });
                    if !metadata {
                        self.output(
                            &method,
                            &serde_json::to_string_pretty(&payload).unwrap_or_default(),
                        );
                    }
                }
                RunEventDto::RalphLoop {
                    iteration,
                    max_iterations,
                    status,
                } => {
                    use workbench_protocol::events::run::RalphLoopStatusDto::*;
                    let state = match status {
                        Started => "started",
                        Completed => "completed",
                        Failed => "failed",
                        Stopped => "stopped at max iterations",
                    };
                    self.output(
                        "Ralph loop",
                        &format!("iteration {iteration}/{max_iterations}: {state}"),
                    );
                }
                RunEventDto::Usage { .. } | RunEventDto::SessionInfo { .. } => {}
            }
        }
        if let Some(id) = selected_permission {
            self.choosing = self
                .permissions
                .front()
                .is_some_and(|request| request.id == id);
        }
        self.sequence = self.sequence.max(replay.last_sequence);
        self.terminal = replay.terminal;
        if self.terminal {
            self.history.end_run();
            self.status = "Session ended".into();
            self.permissions.clear();
            self.choosing = false;
        }
    }

    pub fn paste(&mut self, text: &str) {
        if self.run.is_some() && self.permissions.is_empty() && !self.terminal {
            self.draft.insert(text);
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> ChatAction {
        if key.code == KeyCode::Esc {
            if self.run.is_none() && self.writing {
                return ChatAction::Stay;
            }
            if self.choosing {
                self.choosing = false;
                return ChatAction::Stay;
            }
            return ChatAction::Back;
        }
        if let Some(picker) = &mut self.picker {
            if let Some(index) = picker.state.selected() {
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        picker.state.select(Some(index.saturating_sub(1)))
                    }
                    KeyCode::Down | KeyCode::Char('j') => picker.state.select(Some(
                        (index + 1).min(
                            picker
                                .agents
                                .as_ref()
                                .map_or(picker.sessions.len(), Vec::len)
                                - 1,
                        ),
                    )),
                    KeyCode::Enter if !self.writing => {
                        let (agent, session) = match &picker.agents {
                            Some(agents) => (agents[index].id.clone(), None),
                            None => {
                                let saved = &picker.sessions[index];
                                (saved.agent_id.clone(), Some(saved.clone()))
                            }
                        };
                        self.provider = Some(agent.clone());
                        let client = self.client.clone();
                        let cwd = picker.cwd.clone();
                        let bench = picker.bench.clone();
                        let bench_key = picker.bench_key.clone();
                        let start_key = picker
                            .start_keys
                            .entry((agent.clone(), session.as_ref().map(|s| s.id.clone())))
                            .or_insert_with(IdempotencyKey::random)
                            .clone();
                        self.writing = true;
                        self.status = if session.is_some() {
                            "Resuming…"
                        } else {
                            "Creating session…"
                        }
                        .into();
                        self.jobs.spawn(async move {
                            let start = session
                                .as_ref()
                                .map_or(SessionStart::Fresh(&agent), SessionStart::Resume);
                            Update::Started(
                                client
                                    .start(
                                        &cwd,
                                        bench,
                                        start,
                                        &ModelSelection::default(),
                                        bench_key,
                                        start_key,
                                    )
                                    .await,
                            )
                        });
                    }
                    _ => {}
                }
            }
            return ChatAction::Stay;
        }
        let Some(run) = self.run.clone() else {
            return ChatAction::Stay;
        };
        if self.choosing {
            if let KeyCode::Char(c) = key.code {
                if let Some((permission, option)) =
                    c.to_digit(10).and_then(|n| n.checked_sub(1)).and_then(|i| {
                        let p = self.permissions.front()?;
                        Some((p.id.clone(), p.options.get(i as usize)?.option_id.clone()))
                    })
                {
                    let client = self.client.clone();
                    self.writing = true;
                    self.choosing = false;
                    self.jobs.spawn(async move {
                        Update::Answered(client.respond(&run, &permission, &option).await)
                    });
                }
            }
            return ChatAction::Stay;
        }
        match key.code {
            KeyCode::F(2) if !self.permissions.is_empty() && !self.writing => self.choosing = true,
            KeyCode::Tab
                if key.modifiers.is_empty() && self.permissions.is_empty() && !self.terminal =>
            {
                self.draft.complete()
            }
            KeyCode::PageUp => {
                self.reading_history
                    .get_or_insert_with(|| self.history.clone());
                self.offset = self.offset.saturating_add(8);
            }
            KeyCode::PageDown => {
                self.offset = self.offset.saturating_sub(8);
                if self.offset == 0 {
                    self.reading_history = None;
                }
            }
            KeyCode::End if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.reading_history = None;
                self.offset = 0;
            }
            KeyCode::Left
            | KeyCode::Right
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::Backspace
            | KeyCode::Delete
                if self.permissions.is_empty() && !self.terminal =>
            {
                self.draft.edit(key.code)
            }
            KeyCode::Enter if key.modifiers.contains(KeyModifiers::ALT) => self.paste("\n"),
            KeyCode::Enter
                if key.modifiers.is_empty()
                    && self.permissions.is_empty()
                    && self.draft.text() == crate::prompt::EXIT_COMMAND =>
            {
                return ChatAction::Exit;
            }
            KeyCode::Enter
                if !self.writing
                    && self.ready
                    && !self.terminal
                    && self.read_error.is_none()
                    && self.permissions.is_empty()
                    && !self.draft.text().trim().is_empty() =>
            {
                let text = self.draft.take();
                let key = match &self.last_submission {
                    Some((previous, key)) if previous == &text => key.clone(),
                    _ => IdempotencyKey::random(),
                };
                self.last_submission = Some((text.clone(), key.clone()));
                self.status = SENDING.into();
                self.reading_history = None;
                self.offset = 0;
                self.writing = true;
                let client = self.client.clone();
                self.jobs.spawn(async move {
                    let result = client.prompt(&run, &text, key).await;
                    Update::Sent(text, result)
                });
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.paste(c.encode_utf8(&mut [0; 4]))
            }
            _ => {}
        }
        ChatAction::Stay
    }

    pub fn draw(&mut self, frame: &mut Frame, view: &crate::view::View, expanded_tools: bool) {
        let [body, footer] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(frame.area());
        if let Some(picker) = &mut self.picker {
            let benches = view.live_benches(&self.client);
            let (title, action, items): (_, _, Vec<ListItem>) = if let Some(agents) = &picker.agents
            {
                (
                    " New session · select agent ",
                    "Enter create",
                    agents
                        .iter()
                        .map(|a| {
                            ListItem::new(format!("{} · {}", display(&a.label), display(&a.id)))
                        })
                        .collect(),
                )
            } else {
                (
                    " Saved sessions ",
                    "Enter resume",
                    picker
                        .sessions
                        .iter()
                        .map(|s| {
                            ListItem::new(format!(
                                "[{}] {} · {} · {}",
                                saved_state(benches, &picker.cwd, &s.agent_id, &s.id),
                                display(&s.agent_id),
                                display(s.title.as_deref().unwrap_or(&s.id)),
                                display(s.updated_at.as_deref().unwrap_or(""))
                            ))
                        })
                        .collect(),
                )
            };
            frame.render_stateful_widget(
                List::new(items)
                    .block(Block::bordered().title(title))
                    .highlight_symbol("› ")
                    .highlight_style(Style::default().add_modifier(Modifier::BOLD)),
                body,
                &mut picker.state,
            );
            frame.render_widget(
                Paragraph::new(format!("{}\n↑/↓ select   {action}   Esc back", self.status)),
                footer,
            );
            return;
        }
        let [transcript, input] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(5)]).areas(body);
        let history = self.reading_history.as_mut().unwrap_or(&mut self.history);
        self.offset = draw_tail(
            frame,
            transcript,
            history.render(transcript.width, expanded_tools),
            self.offset,
        );
        if self.offset == 0 {
            self.reading_history = None;
        }
        if let Some(permission) = self.permissions.front() {
            let options = permission
                .options
                .iter()
                .enumerate()
                .map(|(i, opt)| format!("{} {}", i + 1, display(&opt.name)))
                .collect::<Vec<_>>()
                .join("   ");
            frame.render_widget(
                Paragraph::new(format!("{}\n{}", display(&permission.title), options))
                    .wrap(Wrap { trim: false })
                    .block(Block::bordered().title(if self.choosing {
                        " Permission · press option number "
                    } else {
                        " Permission · F2 to choose "
                    })),
                input,
            );
        } else {
            crate::prompt::draw(
                frame,
                input,
                &self.draft,
                !self.terminal,
                self.status == SENDING,
            );
        }
        frame.render_widget(
            Paragraph::new(format!(
                "{}{}\n^T {} tools   Enter send   Alt+Enter newline   PgUp/PgDn scroll   Esc back",
                self.read_error.as_deref().unwrap_or(&self.status),
                if self.reading_history.is_some() {
                    " · reading history (Ctrl+End for latest)"
                } else {
                    ""
                },
                if expanded_tools { "collapse" } else { "expand" }
            )),
            footer,
        );
    }
}

fn saved_state(
    benches: Option<&[workbench_protocol::operations::bench::BenchSummaryDto]>,
    cwd: &str,
    agent: &str,
    session: &str,
) -> &'static str {
    let Some(benches) = benches else {
        return "unknown";
    };
    let mut state = "not running";
    for run in benches
        .iter()
        .filter(|b| std::path::Path::new(&b.working_directory) == std::path::Path::new(cwd))
        .flat_map(|b| &b.runs)
    {
        if run.agent_id.as_deref().is_some_and(|id| id != agent)
            || run
                .provider_session_id
                .as_deref()
                .is_some_and(|id| id != session)
        {
            continue;
        }
        if run.agent_id.is_none() || run.provider_session_id.is_none() {
            if state == "not running" {
                state = "unknown";
            }
        } else {
            match run.state.as_str() {
                "busy" => return "busy",
                "idle" => state = "idle",
                _ if state == "not running" => state = "unknown",
                _ => {}
            }
        }
    }
    state
}

fn auth_recovery(message: &str, provider: Option<&str>) -> Option<&'static str> {
    let lower = message.to_ascii_lowercase();
    if !lower.contains("authentication_failed") && !lower.contains("oauth session expired") {
        return None;
    }
    Some(match provider {
        Some("claude-code") => "Run claude auth login as the AW server user, then resume the saved session and resend your prompt.",
        Some("codex") => "Run codex login as the AW server user, then resume the saved session and resend your prompt.",
        _ => "Sign in to the session's provider as the AW server user, then resume the saved session and resend your prompt.",
    })
}

fn draw_tail(frame: &mut Frame, area: Rect, text: ratatui::text::Text<'_>, offset: usize) -> usize {
    if area.is_empty() {
        return 0;
    }
    let mut rows = Vec::with_capacity(text.lines.len());
    let mut height = 0;
    for line in text.lines {
        let style = line.style;
        let paragraph = Paragraph::new(line).style(style).wrap(Wrap { trim: false });
        let count = paragraph.line_count(area.width);
        rows.push((height, count, paragraph));
        height += count;
    }
    let bottom = height.saturating_sub(usize::from(area.height));
    let offset = offset.min(bottom);
    let top = bottom - offset;
    let end = top + usize::from(area.height);
    for (start, count, paragraph) in rows {
        let first = start.max(top);
        let last = (start + count).min(end);
        if first < last {
            let rect = Rect::new(
                area.x,
                area.y + (first - top) as u16,
                area.width,
                (last - first) as u16,
            );
            frame.render_widget(paragraph.scroll(((first - start) as u16, 0)), rect);
        }
    }
    offset
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(super) fn test_chat() -> Chat {
        use std::{fs, os::unix::fs::PermissionsExt, sync::Arc};
        use workbench_client::{
            application::admission::CallerProfile, infrastructure::locator::read_descriptor,
        };
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().canonicalize().unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
        let path = parent.join("server.json");
        fs::write(
            &path,
            serde_json::json!({
                "formatVersion": 1, "mode": "server", "instanceId": "test", "serverEpoch": "e",
                "baseUrl": "http://127.0.0.1:1", "protocolVersions": [1], "storageSchemaVersion": 2,
                "ownerToken": "test"
            })
            .to_string(),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let client = SessionClient::new(Arc::new(
            read_descriptor(&path, CallerProfile::Owner).unwrap(),
        ));
        Chat::attach(
            client,
            RunAddress {
                bench_id: "bench".into(),
                run_id: "run".into(),
            },
        )
    }

    pub(crate) fn replay_history(
        events: Vec<workbench_protocol::operations::run::RunReplayEventDto>,
    ) -> crate::transcript::Transcript {
        let run_id = events.first().unwrap().run_id.clone();
        let last = events.last().unwrap();
        let mut chat = test_chat();
        chat.run.as_mut().unwrap().run_id.clone_from(&run_id);
        chat.apply(RunReplayDto {
            run_id,
            last_sequence: last.sequence,
            terminal: last.terminal,
            first_retained_sequence: Some(events[0].sequence),
            gap_detected: false,
            events,
        });
        chat.history
    }

    #[tokio::test]
    async fn local_and_remote_prompts_only_appear_when_replayed() {
        use serde_json::json;
        let mut chat = test_chat();
        chat.ready = true;
        chat.paste("again");
        chat.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!chat.history.render(80, true).to_string().contains("again"));
        assert_eq!(chat.status, SENDING);
        // One submission from this TUI and a second, identical one from the desktop.
        let replay: RunReplayDto = serde_json::from_value(json!({
            "runId":"run", "lastSequence":2, "terminal":false, "gapDetected":false,
            "events":[
                {"runId":"run","sequence":1,"terminal":false,"event":{"type":"userMessage","text":"again"}},
                {"runId":"run","sequence":2,"terminal":false,"event":{"type":"userMessage","text":"again"}}
            ]
        })).unwrap();
        chat.apply(replay.clone());
        chat.apply(replay);
        assert_eq!(
            chat.history.render(80, true).to_string(),
            "You: again\nYou: again"
        );
    }

    #[tokio::test]
    async fn continuous_reader_and_late_reader_share_the_retained_suffix() {
        let mut continuous = test_chat();
        let mut late = test_chat();
        let snapshot = |start, end: u64, gap| {
            let events = (start..=end)
                .map(|sequence| {
                    serde_json::json!({
                        "runId":"run", "sequence":sequence,"terminal":false,
                        "event":{"type":"agentMessage","text":format!("[{sequence}]")}
                    })
                })
                .collect::<Vec<_>>();
            serde_json::from_value(serde_json::json!({
                "runId":"run","lastSequence":end,"firstRetainedSequence":end.saturating_sub(512)+1,
                "terminal":false,"gapDetected":gap,"events":events
            }))
            .unwrap()
        };
        continuous.apply(snapshot(1, 512, false));
        continuous.apply(snapshot(513, 515, false));
        late.apply(snapshot(4, 515, true));
        let text = continuous.history.render(80, true).to_string();
        assert_eq!(text, late.history.render(80, true).to_string());
        assert!(text.starts_with("앞부분 생략"));
        assert!(!text.contains("[3]"));
        assert!(text.contains("[4]"));
    }

    #[tokio::test]
    async fn replay_gap_replaces_the_old_prefix_once_at_the_retained_boundary() {
        let mut chat = test_chat();
        let replay = |sequence: u64, gap: bool, text: &str| {
            serde_json::from_value(serde_json::json!({
                "runId": "run", "lastSequence": sequence, "terminal": false, "gapDetected": gap,
                "events": [{"runId":"run","sequence":sequence,"terminal":false,
                            "event":{"type":"userMessage","text":text}}]
            }))
            .unwrap()
        };
        chat.apply(replay(1, false, "expired"));
        chat.apply(replay(514, true, "first retained"));
        chat.apply(replay(514, true, "first retained"));
        chat.apply(replay(515, false, "next"));
        assert_eq!(
            chat.history.render(40, true).to_string(),
            "앞부분 생략\nYou: first retained\nYou: next"
        );
    }

    #[test]
    fn paints_complete_prompt_rows_and_renders_reply_at_left_edge() {
        use ratatui::{backend::TestBackend, style::Color, Terminal};

        let mut history = crate::transcript::Transcript::default();
        history.chunk("You", "one two\n\nthree", false);
        history.chunk("Agent", "**reply**", false);
        let mut terminal = Terminal::new(TestBackend::new(9, 4)).unwrap();
        terminal
            .draw(|frame| {
                let area = frame.area();
                draw_tail(frame, area, history.render(area.width, false), 0);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        // The first prompt row has scrolled off the top.
        for y in 0..3 {
            assert_eq!(buffer[(8, y)].bg, Color::Indexed(236));
        }
        assert_eq!(buffer[(0, 3)].symbol(), "r");
        assert_eq!(buffer[(8, 3)].bg, Color::Reset);
    }

    #[test]
    fn expired_session_shows_provider_recovery() {
        let error = r#"JSON-RPC error -32603: Failed to authenticate: OAuth session expired and could not be refreshed ({"errorKind":"authentication_failed"})"#;
        assert!(auth_recovery(error, Some("claude-code"))
            .unwrap()
            .contains("claude auth login"));
        assert!(auth_recovery(error, None)
            .unwrap()
            .contains("session's provider"));
        assert_eq!(
            auth_recovery("JSON-RPC error -32603: Internal error", Some("claude-code")),
            None
        );
    }
}

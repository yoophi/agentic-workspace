use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use workbench_protocol::operations::project::ProjectDto;

use crate::{data::Snapshot, view::display};

#[derive(Default)]
pub struct ProjectScreen {
    pub project_id: String,
    name: String,
    info: String,
    state: ListState,
    entries: Vec<(String, String, Option<String>)>,
}

impl ProjectScreen {
    pub fn refresh(&mut self, project: &ProjectDto, snapshot: &Snapshot) {
        self.project_id.clone_from(&project.id);
        self.name = display(&project.name);
        self.info = format!(
            "{}\n{}",
            display(&project.working_directory),
            display(project.description.as_deref().unwrap_or_default())
        );
        let mut entries = Vec::new();
        for bench in snapshot.benches.iter().filter(|bench| {
            std::path::Path::new(&bench.working_directory)
                == std::path::Path::new(&project.working_directory)
        }) {
            entries.push((
                bench.bench_id.clone(),
                format!("{} · {} runs", display(&bench.bench_id), bench.runs.len()),
                None,
            ));
            for run in &bench.runs {
                entries.push((
                    run.run_id.clone(),
                    format!("  [{}] {}", display(&run.state), display(&run.run_id)),
                    Some(bench.bench_id.clone()),
                ));
            }
        }
        let selected = self
            .state
            .selected()
            .and_then(|idx| self.entries.get(idx))
            .and_then(|(id, _, bench)| {
                entries
                    .iter()
                    .position(|entry| &entry.0 == id && &entry.2 == bench)
            });
        self.state
            .select((!entries.is_empty()).then_some(selected.unwrap_or(0)));
        self.entries = entries;
    }

    pub fn selected_run(&self) -> Option<super::chat::RunAddress> {
        let (id, _, bench) = self.entries.get(self.state.selected()?)?;
        Some(super::chat::RunAddress {
            bench_id: bench.clone()?,
            run_id: id.clone(),
        })
    }

    pub fn move_by(&mut self, delta: isize) {
        if let Some(index) = self.state.selected() {
            self.state.select(Some(
                index
                    .saturating_add_signed(delta)
                    .min(self.entries.len() - 1),
            ));
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect) {
        let info = Paragraph::new(self.info.as_str())
            .block(Block::bordered().title(format!(" Projects / {} ", self.name)))
            .wrap(Wrap { trim: false });
        let height = (area.height / 3).clamp(3, 8);
        let [header, body] =
            Layout::vertical([Constraint::Length(height), Constraint::Min(1)]).areas(area);
        frame.render_widget(info, header);
        let border = Block::bordered().title(" Benches and runs in this directory ");
        if self.entries.is_empty() {
            frame.render_widget(
                Paragraph::new("No open benches in this directory").block(border),
                body,
            );
        } else {
            let rows = self
                .entries
                .iter()
                .map(|(_, label, _)| ListItem::new(label.as_str()));
            frame.render_stateful_widget(
                List::new(rows)
                    .block(border)
                    .highlight_symbol("› ")
                    .highlight_style(Style::default().add_modifier(Modifier::BOLD)),
                body,
                &mut self.state,
            );
        }
    }
}

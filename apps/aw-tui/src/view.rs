use ratatui::{
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, List, ListItem, ListState, Paragraph, Tabs, Wrap},
    Frame,
};
use workbench_client::ports::ClientError;

use crate::{data::Snapshot, project::ProjectScreen};

#[derive(Default)]
struct Entry {
    id: String,
    label: String,
    details: Vec<String>,
}

// All server text is data, including control characters in paths or descriptions.
pub(crate) fn display(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[derive(Default)]
struct Page {
    rows: Vec<Entry>,
    state: ListState,
}

impl Page {
    fn replace(&mut self, rows: Vec<Entry>) {
        let old = self.state.selected().unwrap_or_default();
        let selected = self
            .rows
            .get(old)
            .and_then(|entry| rows.iter().position(|row| row.id == entry.id));
        self.state
            .select((!rows.is_empty()).then(|| selected.unwrap_or(old.min(rows.len() - 1))));
        self.rows = rows;
    }
}

#[derive(Default)]
pub struct View {
    pages: [Page; 3],
    tab: usize,
    loaded: bool,
    snapshot: Snapshot,
    project: Option<ProjectScreen>,
    error: Option<ClientError>,
}

impl View {
    pub fn update(&mut self, result: Result<Snapshot, ClientError>) {
        let snapshot = match result {
            Ok(data) => data,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        self.error = None;
        self.loaded = true;
        self.pages[0].replace(
            snapshot
                .projects
                .iter()
                .map(|project| Entry {
                    label: display(&project.name),
                    details: vec![
                        display(&project.working_directory),
                        display(project.description.as_deref().unwrap_or_default()),
                    ],
                    id: project.id.clone(),
                })
                .collect(),
        );
        let mut benches = Vec::new();
        let mut runs = Vec::new();
        for bench in &snapshot.benches {
            let directory = display(&bench.working_directory);
            benches.push(Entry {
                label: directory.clone(),
                details: vec![
                    display(&bench.bench_id),
                    format!(
                        "Owner {} · {} runs",
                        display(&bench.owner),
                        bench.runs.len()
                    ),
                ],
                id: bench.bench_id.clone(),
            });
            for run in &bench.runs {
                runs.push(Entry {
                    label: format!("[{}] {}", display(&run.state), display(&run.run_id)),
                    details: vec![
                        directory.clone(),
                        format!("Bench {}", display(&bench.bench_id)),
                    ],
                    id: run.run_id.clone(),
                });
            }
        }
        self.pages[1].replace(benches);
        self.pages[2].replace(runs);
        if let Some(screen) = &mut self.project {
            if let Some(project) = snapshot.projects.iter().find(|p| p.id == screen.project_id) {
                screen.refresh(project, &snapshot);
            } else {
                self.project = None;
            }
        }
        self.snapshot = snapshot;
    }

    pub fn open_project(&mut self) {
        if self.tab == 0 && self.project.is_none() {
            if let Some(project) = self.pages[0]
                .state
                .selected()
                .and_then(|i| self.snapshot.projects.get(i))
            {
                let mut screen = ProjectScreen::default();
                screen.refresh(project, &self.snapshot);
                self.project = Some(screen);
            }
        }
    }

    pub fn back(&mut self) -> bool {
        self.project.take().is_some()
    }

    pub fn switch(&mut self, delta: isize) {
        if self.project.is_some() {
            return;
        }
        self.tab = (self.tab as isize + delta).rem_euclid(self.pages.len() as isize) as usize;
    }

    pub fn move_by(&mut self, delta: isize) {
        if let Some(project) = &mut self.project {
            return project.move_by(delta);
        }
        let page = &mut self.pages[self.tab];
        if let Some(selected) = page.state.selected() {
            page.state.select(Some(
                selected
                    .saturating_add_signed(delta)
                    .min(page.rows.len() - 1),
            ));
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, pending: bool) {
        let [content, status, keys] = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        if let Some(screen) = &mut self.project {
            screen.draw(frame, content);
        } else {
            self.draw_overview(frame, content);
        }
        let message = match &self.error {
            Some(error) if self.loaded => {
                format!("Last refresh failed · {error} · showing previous data")
            }
            Some(error) => format!("Connection failed · {error} · retrying"),
            None if pending || !self.loaded => "Refreshing…".into(),
            None => "Connected · refresh every 5s".into(),
        };
        frame.render_widget(Paragraph::new(message), status);
        let help = if self.project.is_some() {
            "Esc back   ↑/↓ select   r refresh   q quit"
        } else if self.tab == 0 {
            "Enter/o open   Tab switch   ↑/↓ select   r refresh   q quit"
        } else {
            "Tab switch   ↑/↓ select   r refresh   q quit"
        };
        frame.render_widget(Paragraph::new(help), keys);
    }

    fn draw_overview(&mut self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let [tabs, body, detail] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Max(5),
        ])
        .areas(area);
        let titles = ["Projects", "Benches", "Runs"];
        let accent = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);
        frame.render_widget(
            Tabs::new(titles)
                .select(self.tab)
                .highlight_style(accent)
                .block(Block::new().title("Agentic Workbench")),
            tabs,
        );

        let page = &mut self.pages[self.tab];
        let border =
            Block::bordered().title(format!(" {} ({}) ", titles[self.tab], page.rows.len()));
        if page.rows.is_empty() {
            let message = if self.loaded {
                "No entries"
            } else {
                "Waiting for server data"
            };
            frame.render_widget(Paragraph::new(message).block(border), body);
        } else {
            let items = page
                .rows
                .iter()
                .map(|row| ListItem::new(row.label.as_str()));
            frame.render_stateful_widget(
                List::new(items)
                    .block(border)
                    .highlight_symbol("› ")
                    .highlight_style(accent),
                body,
                &mut page.state,
            );
        }
        if let Some(row) = page.state.selected().and_then(|i| page.rows.get(i)) {
            let details: Vec<_> = row.details.iter().map(|s| Line::from(s.as_str())).collect();
            frame.render_widget(
                Paragraph::new(details)
                    .wrap(Wrap { trim: false })
                    .block(Block::bordered().title(" Details ")),
                detail,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use workbench_protocol::operations::bench::{BenchRunDto, BenchSummaryDto};

    #[test]
    fn refresh_tracks_selected_run_through_reordering_disconnect_and_removal() {
        fn snapshot(ids: &[&str]) -> Snapshot {
            Snapshot {
                projects: vec![],
                benches: vec![BenchSummaryDto {
                    bench_id: "bench".into(),
                    owner: "owner".into(),
                    working_directory: "/work".into(),
                    runs: ids
                        .iter()
                        .map(|id| BenchRunDto {
                            run_id: id.to_string(),
                            state: "busy".into(),
                        })
                        .collect(),
                }],
            }
        }
        let mut view = View::default();
        view.switch(-1);
        view.update(Ok(snapshot(&["first", "second"])));
        view.move_by(1);
        view.update(Ok(snapshot(&["second", "first"])));
        view.update(Err(ClientError::Unavailable));
        let page = &view.pages[view.tab];
        assert_eq!(
            page.rows[page.state.selected().unwrap()].label,
            "[busy] second"
        );
        view.update(Ok(snapshot(&[])));
        view.move_by(-1);
        assert_eq!(view.pages[view.tab].state.selected(), None);
        assert!(view.error.is_none());
    }
}

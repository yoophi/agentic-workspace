use ratatui::{
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Paragraph},
    Frame,
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub const EXIT_COMMAND: &str = "/exit";

#[derive(Default)]
pub struct Draft {
    text: String,
    cursor: usize,
}

impl Draft {
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn exit_completion(&self) -> Option<&'static str> {
        if self.cursor != self.text.len() || !self.text.starts_with('/') {
            return None;
        }
        EXIT_COMMAND
            .strip_prefix(self.text.as_str())
            .filter(|suffix| !suffix.is_empty())
    }

    pub fn complete(&mut self) {
        if let Some(suffix) = self.exit_completion() {
            self.insert(suffix);
        }
    }

    pub fn take(&mut self) -> String {
        self.cursor = 0;
        std::mem::take(&mut self.text)
    }
    fn next(&self) -> usize {
        self.cursor
            + self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }
    fn previous(&self) -> usize {
        self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    // Editing can join the surrounding code points into one grapheme.
    fn snap_forward(&mut self, byte: usize) {
        self.cursor = self
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|i| *i >= byte)
            .unwrap_or(self.text.len());
    }
    pub fn insert(&mut self, value: &str) {
        if value.len().saturating_add(self.text.len()) > 64 * 1024 {
            return;
        }
        let value: String = value
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect();
        self.text.insert_str(self.cursor, &value);
        self.snap_forward(self.cursor + value.len());
    }
    pub fn edit(&mut self, key: crossterm::event::KeyCode) {
        use crossterm::event::KeyCode::*;
        match key {
            Left => self.cursor = self.previous(),
            Right => self.cursor = self.next(),
            Home => self.cursor = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1),
            End => {
                self.cursor += self.text[self.cursor..]
                    .find('\n')
                    .unwrap_or(self.text.len() - self.cursor)
            }
            Backspace | Delete => {
                let (a, b) = if key == Backspace {
                    (self.previous(), self.cursor)
                } else {
                    (self.cursor, self.next())
                };
                self.text.replace_range(a..b, "");
                self.snap_forward(a);
            }
            _ => {}
        }
    }
}

fn rows(draft: &Draft, width: usize) -> (Vec<String>, (usize, usize)) {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut column = 0;
    let mut cursor = (0, 0);
    for (byte, grapheme) in draft.text.grapheme_indices(true) {
        let cells = grapheme.width();
        if grapheme != "\n" && column > 0 && column + cells > width {
            rows.push(std::mem::take(&mut row));
            column = 0;
        }
        if byte == draft.cursor {
            cursor = (rows.len(), column.min(width - 1));
        }
        if grapheme == "\n" {
            rows.push(std::mem::take(&mut row));
            column = 0;
        } else {
            row.push_str(grapheme);
            column += cells;
        }
    }
    rows.push(row);
    if column >= width {
        rows.push(String::new());
        column = 0;
    }
    if draft.cursor == draft.text.len() {
        cursor = (rows.len() - 1, column);
    }
    (rows, cursor)
}

pub(crate) fn user_style() -> Style {
    Style::new().bg(Color::Indexed(236)).fg(Color::White)
}

pub fn draw(frame: &mut Frame, area: Rect, draft: &Draft, editable: bool, sending: bool) {
    let block = Block::bordered()
        .title(if sending {
            " Prompt · Sending… "
        } else if editable && draft.exit_completion().is_some() {
            " Prompt · Tab → /exit "
        } else {
            " Prompt "
        })
        .style(user_style())
        .border_style(Style::new().fg(if editable { Color::Cyan } else { Color::Gray }));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let (lines, (row, column)) = rows(draft, inner.width.into());
    let height = usize::from(inner.height);
    let start = row.saturating_sub(height - 1);
    let end = (start + height).min(lines.len());
    frame.render_widget(Paragraph::new(lines[start..end].join("\n")), inner);
    if editable {
        frame.set_cursor_position((inner.x + column as u16, inner.y + (row - start) as u16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completes_only_a_matching_command_at_the_end_of_the_draft() {
        for prefix in ["/", "/e", "/ex", "/exi"] {
            let mut draft = Draft::default();
            draft.insert(prefix);
            assert!(draft.exit_completion().is_some());
            draft.complete();
            assert_eq!(draft.text(), EXIT_COMMAND);
            assert!(draft.exit_completion().is_none());
        }
        for literal in ["", "exit", "/example", "a /e", "/ex\n", "/exit now"] {
            let mut draft = Draft::default();
            draft.insert(literal);
            draft.complete();
            assert_eq!(draft.text(), literal);
        }
        let mut draft = Draft::default();
        draft.insert("/ex");
        draft.edit(crossterm::event::KeyCode::Left);
        assert!(draft.exit_completion().is_none());
    }

    #[test]
    fn draws_visible_cursor_on_last_input_row_with_prompt_background() {
        use ratatui::{
            backend::{Backend, TestBackend},
            Terminal,
        };
        let mut terminal = Terminal::new(TestBackend::new(8, 4)).unwrap();
        let mut draft = Draft::default();
        draft.insert("가나다라\nabc");
        terminal
            .draw(|frame| draw(frame, frame.area(), &draft, true, false))
            .unwrap();
        let pos = terminal.backend_mut().get_cursor_position().unwrap();
        assert_eq!((pos.x, pos.y), (4, 2));
        assert_eq!(terminal.backend().buffer()[(1, 2)].bg, Color::Indexed(236));
        assert_eq!(terminal.backend().buffer()[(1, 1)].symbol(), "라");
    }

    #[test]
    fn cursor_follows_cells_wrap_and_newlines() {
        for (text, expected, pos) in [
            ("가e\u{301}나", vec!["가e\u{301}", "나"], (1, 2)),
            ("ab가", vec!["ab가", ""], (1, 0)),
            ("1234\n", vec!["1234", ""], (1, 0)),
        ] {
            let mut draft = Draft::default();
            draft.insert(text);
            let (lines, cursor) = rows(&draft, 4);
            assert_eq!(lines, expected);
            assert_eq!(cursor, pos);
        }
    }

    #[test]
    fn edits_graphemes_inside_multiline_draft() {
        use crossterm::event::KeyCode::*;
        let mut draft = Draft::default();
        draft.insert("가\n👩‍💻e\u{301}끝");
        draft.edit(Home);
        draft.edit(Delete);
        draft.edit(Right);
        draft.edit(Backspace);
        draft.insert("중간");
        assert_eq!(draft.text(), "가\n중간끝");
        assert_eq!(rows(&draft, 5).1, (2, 0));
        draft.edit(End);
        assert_eq!(draft.take(), "가\n중간끝");
        draft.insert("새");
        assert_eq!(draft.text(), "새");
    }
}

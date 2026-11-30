use ratatui::{
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Paragraph},
    Frame,
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Wrap the draft and place the insertion point using the same terminal-cell widths.
fn rows(draft: &str, width: usize) -> (Vec<String>, usize) {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut column = 0;
    for grapheme in draft.graphemes(true) {
        if grapheme == "\n" {
            rows.push(std::mem::take(&mut row));
            column = 0;
            continue;
        }
        let cells = grapheme.width();
        if column > 0 && column + cells > width {
            rows.push(std::mem::take(&mut row));
            column = 0;
        }
        row.push_str(grapheme);
        column += cells;
    }
    rows.push(row);
    if column >= width {
        rows.push(String::new());
        column = 0;
    }
    (rows, column)
}

pub fn draw(frame: &mut Frame, area: Rect, draft: &str, editable: bool) {
    let block = Block::bordered()
        .title(" Prompt ")
        .style(Style::new().bg(Color::Indexed(236)).fg(Color::White))
        .border_style(Style::new().fg(if editable { Color::Cyan } else { Color::Gray }));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let (lines, column) = rows(draft, inner.width.into());
    let start = lines.len().saturating_sub(inner.height.into());
    let visible = &lines[start..];
    frame.render_widget(Paragraph::new(visible.join("\n")), inner);
    if editable {
        frame.set_cursor_position((inner.x + column as u16, inner.y + visible.len() as u16 - 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draws_visible_cursor_on_last_input_row_with_prompt_background() {
        use ratatui::{
            backend::{Backend, TestBackend},
            Terminal,
        };
        let mut terminal = Terminal::new(TestBackend::new(8, 4)).unwrap();
        terminal
            .draw(|frame| draw(frame, frame.area(), "가나다라\nabc", true))
            .unwrap();
        let pos = terminal.backend_mut().get_cursor_position().unwrap();
        assert_eq!((pos.x, pos.y), (4, 2));
        assert_eq!(terminal.backend().buffer()[(1, 2)].bg, Color::Indexed(236));
        assert_eq!(terminal.backend().buffer()[(1, 1)].symbol(), "라");
    }

    #[test]
    fn cursor_follows_cells_wrap_and_newlines() {
        assert_eq!(
            rows("가e\u{301}나", 4),
            (vec!["가e\u{301}".into(), "나".into()], 2)
        );
        assert_eq!(rows("ab가", 4), (vec!["ab가".into(), "".into()], 0));
        assert_eq!(rows("1234\n", 4), (vec!["1234".into(), "".into()], 0));
    }
}

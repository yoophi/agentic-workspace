use std::collections::VecDeque;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span, Text};

#[derive(Clone, Default)]
pub struct Transcript {
    entries: VecDeque<Entry>,
    bytes: usize,
    trimmed: bool,
}

#[derive(Clone)]
struct Entry {
    speaker: Option<&'static str>,
    source: String,
    output: bool,
    tool_output: Option<String>,
    tool: Option<(Option<String>, String)>,
    rendered: Option<(u16, Vec<Line<'static>>)>,
}

/// Agents sometimes wrap their entire formatted reply in a Markdown code fence.
fn markdown_body(source: &str) -> &str {
    let trimmed = source.trim_matches(['\r', '\n']);
    let Some((opening, body)) = trimmed.split_once('\n') else {
        return source;
    };
    let opening = opening.trim_end();
    let unindented = opening.trim_start_matches(' ');
    if opening.len() - unindented.len() > 3 {
        return source;
    }
    let opening = unindented;
    let Some(marker @ (b'`' | b'~')) = opening.bytes().next() else {
        return source;
    };
    let length = opening.bytes().take_while(|b| *b == marker).count();
    let language = opening[length..].trim();
    if length < 3
        || !(language.eq_ignore_ascii_case("markdown") || language.eq_ignore_ascii_case("md"))
    {
        return source;
    }

    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let fence = line.trim_end().trim_start_matches(' ');
        let indent = line.trim_end().len() - fence.len();
        if indent <= 3 && fence.len() >= length && fence.bytes().all(|b| b == marker) {
            return if body[offset + line.len()..].trim().is_empty() {
                &body[..offset]
            } else {
                source
            };
        }
        offset += line.len();
    }
    // Stream the contents while the closing fence is still in flight.
    body
}

fn finished(status: &str) -> bool {
    matches!(status, "completed" | "failed" | "cancelled" | "canceled")
}

fn hint(count: usize, unit: &str) -> Line<'static> {
    Line::styled(
        format!("    + {count} {unit} (^T to expand)"),
        Style::new().fg(Color::Gray),
    )
}

fn preview(text: &str, width: usize, expanded: bool) -> Span<'_> {
    if expanded || text.width() <= width {
        return Span::raw(text);
    }
    let mut used = 0;
    let mut short = String::new();
    for grapheme in text.graphemes(true) {
        used += grapheme.width();
        if used >= width {
            break;
        }
        short.push_str(grapheme);
    }
    short.push('…');
    Span::raw(short)
}

impl Transcript {
    pub fn output(&mut self, label: &str, text: &str) {
        self.push(None, format!("{label}\n{text}"));
        if let Some(entry) = self.entries.back_mut() {
            entry.output = true;
        }
    }

    pub fn line(&mut self, source: &str) {
        self.push(None, source.to_owned());
    }

    pub fn chunk(&mut self, speaker: &'static str, text: &str, continuing: bool) {
        let text: String = text
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        if text.is_empty() {
            return;
        }
        if continuing {
            if let Some(last) = self
                .entries
                .back_mut()
                .filter(|e| e.speaker == Some(speaker))
            {
                last.source.push_str(&text);
                last.rendered = None;
                self.bytes += text.len();
                self.trim();
                return;
            }
        }
        self.push(Some(speaker), text);
    }

    pub fn tool(
        &mut self,
        id: Option<String>,
        title: &str,
        status: &str,
        paths: &[String],
        output: Option<String>,
    ) {
        let previous = id.as_ref().and_then(|id| {
            self.entries.iter().rposition(|entry| {
                entry.tool.as_ref().and_then(|(key, _)| key.as_ref()) == Some(id)
            })
        });
        let title = crate::view::display(title);
        let prior = previous.map(|i| &self.entries[i]);
        let (old_title, old_paths) = prior
            .map(|e| e.source.split_once('\n').unwrap_or((&e.source, "")))
            .unwrap_or(("Tool call", ""));
        let title = if title.is_empty()
            || id
                .as_deref()
                .is_some_and(|key| title.strip_prefix("id=") == Some(key))
        {
            old_title
        } else {
            &title
        };
        let mut source = title.to_owned();
        if paths.is_empty() {
            if !old_paths.is_empty() {
                source.push('\n');
                source.push_str(old_paths);
            }
        } else {
            for path in paths {
                source.push('\n');
                source.push_str(&crate::view::display(path));
            }
        }
        let prior_status = prior.and_then(|e| e.tool.as_ref()).map(|(_, s)| s.as_str());
        let status = match prior_status {
            Some(old) if finished(old) || status.is_empty() => old,
            Some(old @ ("running" | "in_progress" | "inProgress")) if status == "pending" => old,
            _ if status.is_empty() => "running",
            _ => status,
        }
        .to_owned();
        if let Some(i) = previous {
            self.bytes = self.bytes - self.entries[i].source.len() + source.len();
            if let Some(output) = output {
                let previous = self.entries[i].tool_output.replace(output);
                self.bytes += self.entries[i].tool_output.as_deref().unwrap_or("").len();
                self.bytes -= previous.as_deref().unwrap_or("").len();
            }
            self.entries[i].source = source;
            self.entries[i].tool = Some((id, status));
            self.trim();
        } else {
            self.push(None, source);
            if let Some(last) = self.entries.back_mut() {
                last.tool = Some((id, status));
                self.bytes += output.as_deref().unwrap_or("").len();
                last.tool_output = output;
            }
            self.trim();
        }
    }

    pub fn end_run(&mut self) {
        for entry in &mut self.entries {
            if let Some((_, status)) = &mut entry.tool {
                if !finished(status) {
                    *status = "ended_without_result".into();
                }
            }
        }
    }

    fn push(&mut self, speaker: Option<&'static str>, source: String) {
        self.bytes += source.len() + 1;
        self.entries.push_back(Entry {
            speaker,
            source,
            output: false,
            tool_output: None,
            tool: None,
            rendered: None,
        });
        self.trim();
    }

    fn trim(&mut self) {
        if self.bytes <= 128 * 1024 {
            return;
        }
        self.trimmed = true;
        while self.bytes > 96 * 1024 {
            let excess = self.bytes - 96 * 1024;
            let first = self.entries.front_mut().expect("nonempty transcript");
            if excess > first.source.len() || first.tool_output.is_some() {
                self.bytes -=
                    first.source.len() + first.tool_output.as_deref().unwrap_or("").len() + 1;
                self.entries.pop_front();
            } else {
                let mut cut = excess;
                while !first.source.is_char_boundary(cut) {
                    cut += 1;
                }
                first.source.drain(..cut);
                first.rendered = None;
                self.bytes -= cut;
            }
        }
    }

    pub fn render(&mut self, width: u16, expanded: bool) -> Text<'_> {
        let mut lines = Vec::new();
        if self.trimmed {
            lines.push(Line::from("[Older output trimmed]"));
        }
        for group in self
            .entries
            .make_contiguous()
            .chunk_by_mut(|a, b| a.tool.is_some() && b.tool.is_some())
        {
            let hidden = if !expanded && group[0].tool.is_some() {
                group.len().saturating_sub(3)
            } else {
                0
            };
            if hidden > 0 {
                lines.push(hint(hidden, "calls"));
            }
            for entry in &mut group[hidden..] {
                if let Some((_, status)) = &entry.tool {
                    let (badge, color) = match status.as_str() {
                        "completed" => ("✓ Ran".to_owned(), Color::Green),
                        "failed" => ("× Failed".to_owned(), Color::Red),
                        "cancelled" | "canceled" => ("⊘ Cancelled".to_owned(), Color::Yellow),
                        "ended_without_result" => {
                            ("– Ended without result".to_owned(), Color::Gray)
                        }
                        "pending" => ("○ Pending".to_owned(), Color::Yellow),
                        "in_progress" | "inProgress" | "running" => {
                            ("● Running".to_owned(), Color::Cyan)
                        }
                        other => (crate::view::display(other), Color::Gray),
                    };
                    let mut content = entry.source.lines();
                    let title = content.next().unwrap_or("Tool call");
                    let prefix_width = badge.width() + 3;
                    let available = usize::from(width).saturating_sub(prefix_width);
                    let title = preview(title, available, expanded);
                    lines.push(Line::from(vec![
                        Span::styled(badge, Style::new().fg(color)),
                        Span::raw(" · "),
                        title,
                    ]));
                    let output = entry.tool_output.as_deref().unwrap_or("");
                    let mut detail = output.lines().chain(content);
                    if detail.clone().next().is_none() && finished(status) {
                        lines.push(Line::styled(
                            "  └ (no output)",
                            Style::new().fg(Color::Gray),
                        ));
                    } else {
                        let limit = if expanded { usize::MAX } else { 3 };
                        for (i, text) in detail.by_ref().take(limit).enumerate() {
                            lines.push(Line::from(vec![
                                Span::styled(
                                    if i == 0 { "  └ " } else { "    " },
                                    Style::new().fg(Color::Gray),
                                ),
                                preview(text, usize::from(width).saturating_sub(4), expanded),
                            ]));
                        }
                        let hidden = detail.count();
                        if hidden > 0 {
                            lines.push(hint(hidden, "lines"));
                        }
                    }
                } else if entry.output {
                    let mut parts = entry.source.lines();
                    let label = parts.next().unwrap_or_default();
                    let color = if label == "Error" {
                        Color::Red
                    } else {
                        Color::Yellow
                    };
                    lines.push(Line::styled(label, Style::new().fg(color).bold()));
                    lines.extend(parts.map(|s| {
                        Line::from(vec![
                            Span::styled("│ ", Style::new().fg(Color::DarkGray)),
                            Span::raw(s),
                        ])
                    }));
                } else if entry.speaker == Some("Agent") {
                    if entry.rendered.as_ref().is_none_or(|(w, _)| *w != width) {
                        let options = tui_markdown::Options::default().table_width(width.max(1));
                        let parsed = tui_markdown::from_str_with_options(
                            markdown_body(&entry.source),
                            &options,
                        );
                        let rendered = parsed
                            .lines
                            .into_iter()
                            .map(|line| {
                                let spans = line
                                    .spans
                                    .into_iter()
                                    .map(|s| Span::styled(s.content.into_owned(), s.style))
                                    .collect::<Vec<_>>();
                                Line::from(spans).style(line.style)
                            })
                            .collect();
                        entry.rendered = Some((width, rendered));
                    }
                    if let Some((_, cached)) = &entry.rendered {
                        for line in cached {
                            let spans = line
                                .spans
                                .iter()
                                .map(|s| Span::styled(s.content.as_ref(), s.style))
                                .collect::<Vec<_>>();
                            lines.push(Line::from(spans).style(line.style));
                        }
                    }
                } else {
                    let mut plain = Text::from(entry.source.as_str());
                    if let Some(speaker) = entry.speaker {
                        if speaker == "You" {
                            for line in &mut plain.lines {
                                line.style = crate::prompt::user_style();
                            }
                        }
                        if let Some(first) = plain.lines.first_mut() {
                            first.spans.insert(0, Span::raw(format!("{speaker}: ")));
                        }
                    }
                    lines.extend(plain.lines);
                }
            }
        }
        Text::from(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Modifier;

    #[test]
    fn tracks_interleaved_tool_updates_and_preserves_acp_output_lines() {
        let mut history = Transcript::default();
        history.tool(
            Some("read1".into()),
            "Read manifest",
            "pending",
            &["Cargo.toml".into()],
            None,
        );
        history.line("You: hi");
        history.tool(Some("read1".into()), "id=read1", "completed", &[], None);
        history.output("Terminal · output", "first\nsecond");
        let text = history.render(60, false).to_string();
        assert_eq!(text.matches("Read manifest").count(), 1);
        assert!(text.contains("✓ Ran · Read manifest\n  └ Cargo.toml"));
        assert!(text.contains("Terminal · output\n│ first\n│ second"));
    }

    #[test]
    fn tools_transition_independently_and_stop_when_run_ends() {
        let mut history = Transcript::default();
        history.tool(Some("a".into()), "id=a", "pending", &[], None);
        history.tool(Some("b".into()), "Second", "in_progress", &[], None);
        assert!(history
            .render(80, false)
            .to_string()
            .contains("○ Pending · Tool call"));
        history.tool(Some("a".into()), "First", "in_progress", &[], None);
        history.tool(Some("a".into()), "", "pending", &[], None);
        assert!(history
            .render(80, false)
            .to_string()
            .contains("● Running · First"));
        history.tool(Some("a".into()), "", "completed", &[], None);
        history.tool(Some("a".into()), "", "in_progress", &[], None);
        history.tool(Some("orphan".into()), "Third", "failed", &[], None);
        history.end_run();
        assert_eq!(
            history.render(80, false).to_string(),
            "✓ Ran · First\n  └ (no output)\n– Ended without result · Second\n× Failed · Third\n  └ (no output)"
        );
    }

    #[test]
    fn folds_bursts_and_outputs_without_losing_older_updates() {
        let mut history = Transcript::default();
        for tool in ["one", "two", "three", "four", "five"] {
            history.tool(Some(tool.into()), tool, "running", &[], None);
        }
        history.tool(Some("one".into()), "", "failed", &[], None);
        history.tool(
            Some("five".into()),
            "",
            "completed",
            &[],
            Some("a\nb\nc\n  preserved\ne".into()),
        );
        history.line("You: next");
        let compact = history.render(80, false).to_string();
        assert!(compact.contains("+ 2 calls (^T to expand)"));
        assert!(compact.contains("+ 2 lines (^T to expand)"));
        assert!(!compact.contains("Failed · one") && !compact.contains("preserved"));
        let full = history.render(80, true).to_string();
        assert!(full.contains("× Failed · one") && full.contains("      preserved"));
        assert!(!full.contains("to expand"));
        assert_eq!(compact, history.render(80, false).to_string());
    }

    #[test]
    fn keeps_embedded_examples_and_other_code_literal() {
        for source in [
            "Example:\n```markdown\n**x**\n```",
            "```md\n**x**\n```\nExplanation",
            "```rust\n**x**\n```",
            "```\n**x**\n```",
        ] {
            assert_eq!(markdown_body(source), source);
        }
    }

    #[test]
    fn draws_bold_italic_and_combined_emphasis_on_terminal_cells() {
        use ratatui::{
            buffer::Buffer,
            layout::Rect,
            widgets::{Paragraph, Widget},
        };

        for (delimiter, wrapper) in [("*", ""), ("_", ""), ("*", "```markdown"), ("_", "~~~MD")] {
            let mut history = Transcript::default();
            let bold = delimiter.repeat(2);
            let both = delimiter.repeat(3);
            let markdown = format!("{bold}B{bold} {delimiter}I{delimiter} {both}X{both} P");
            if !wrapper.is_empty() {
                history.chunk("Agent", &format!("{wrapper}\n"), false);
            }
            history.chunk("Agent", &markdown, !wrapper.is_empty());
            if !wrapper.is_empty() {
                assert!(history.render(24, false).to_string().contains("B I X P"));
                history.chunk("Agent", &format!("\n{}", &wrapper[..3]), true);
            }

            let area = Rect::new(0, 0, 24, 2);
            let mut buffer = Buffer::empty(area);
            Paragraph::new(history.render(area.width, false)).render(area, &mut buffer);
            for (x, symbol, modifiers) in [
                (0, "B", Modifier::BOLD),
                (2, "I", Modifier::ITALIC),
                (4, "X", Modifier::BOLD | Modifier::ITALIC),
                (6, "P", Modifier::empty()),
            ] {
                let cell = &buffer[(x, 0)];
                assert_eq!(cell.symbol(), symbol);
                assert_eq!(
                    cell.modifier & (Modifier::BOLD | Modifier::ITALIC),
                    modifiers
                );
            }
        }
    }

    #[test]
    fn renders_split_markdown_and_keeps_other_messages_literal() {
        let mut history = Transcript::default();
        history.chunk("You", "**literal**", false);
        history.chunk("Agent", "**강", false);
        let _ = history.render(40, false);
        history.chunk("Agent", "조**\n\n```txt\n**literal code**\n```", true);
        history.line("Error: **literal**");
        let text = history.render(40, false);
        assert!(text
            .lines
            .iter()
            .flat_map(|l| &l.spans)
            .any(|s| s.content == "강조" && s.style.add_modifier.contains(Modifier::BOLD)));
        for value in ["You: **literal**", "**literal code**", "Error: **literal**"] {
            assert!(text.to_string().contains(value));
        }
    }
}

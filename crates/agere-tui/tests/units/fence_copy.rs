//! Fenced code renders without frames and copies its source text.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::json;

use agere_tui::app::{App, Selection};
use agere_tui::selection::{RegionId, ScrollTarget, region};
use agere_tui::ui::markdown;
use agere_tui::utils::transcript_cache::LayoutEntry;

const WIDTH: u16 = 120;
const CODE: &str = concat!(
    "fn main() {\n",
    "    let value = 1;\n",
    "\n",
    "    if value > 0 {\n",
    "        println!(\"{value}\");\n",
    "    }\n",
    "}",
);

fn fenced_app(code: &str) -> App {
    let text = format!("```rust\n{code}\n```");
    let mut app = App::default();
    app.view.transcript.add(&json!({
        "entry": {
            "id": "m1", "type": "message", "role": "assistant",
            "content": [{"type": "text", "text": text}],
            "generationStatus": "completed",
            "createdAt": 1_787_593_260_000u64, "updatedAt": 1_787_593_260_000u64,
            "turnId": "t1", "relatedEntryId": null,
        }
    }));
    let height = markdown::render(&text, WIDTH).len() as u16;
    app.view
        .transcript_cache
        .ensure_context(WIDTH, 0, false, false);
    app.view.transcript_cache.store_layout(
        app.view.transcript.revision(),
        height,
        vec![LayoutEntry {
            index: 0,
            top: 0,
            height,
            prewrapped: true,
        }],
        None,
        Vec::new(),
    );
    app.view.selection_region.area = Rect::new(0, 0, WIDTH, 40);
    app.view.selection_region.document = true;
    // The copy selects the message only: the banner sits above it.
    let banner = app
        .view
        .banner
        .view(&app.session.startup_config, None, WIDTH);
    let top = i32::from(banner.lines().len() as u16 + 1);
    app.view.selection_region.end_exclusive = true;
    app.selection.region = Some(Selection {
        owner: RegionId::Main,
        // Select the entire code block.
        anchor: (0, top),
        head: (WIDTH - 2, top + i32::from(height) - 1),
        pending_copy: false,
        edge_scroll: 0,
        scroll_target: ScrollTarget::Transcript,
        table_cell: None,
        text: String::new(),
    });
    app
}

#[test]
fn a_fence_renders_code_without_a_frame_or_label() {
    let text = format!("```rust\n{CODE}\n```");
    let rows: Vec<String> = markdown::render(&text, WIDTH)
        .iter()
        .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
        .collect();
    assert!(rows.iter().any(|row| row == "  fn main() {"));
    assert!(rows.iter().any(|row| row == "      let value = 1;"));
    assert!(
        rows.iter()
            .all(|row| !row.contains("┌") && !row.contains("rust") && !row.contains("│"))
    );
}

#[test]
fn copying_a_fence_copies_only_its_code() {
    assert_eq!(region::extract_document(&fenced_app(CODE)).unwrap(), CODE);
}

#[test]
fn copying_a_fence_keeps_code_that_quotes_the_box_glyphs() {
    // Box glyphs inside code are part of the source.
    let code = "┌──────┐\n────────\n│ keep │\n└──────┘";
    assert_eq!(region::extract_document(&fenced_app(code)).unwrap(), code);
}

#[test]
fn copying_keeps_rail_colored_content_inside_a_fence() {
    // A syntax color can equal the border on ANSI themes; chrome is
    // positional, so rails-colored content still copies.
    use agere_tui::ui::theme;
    use ratatui::prelude::Widget;
    use ratatui::widgets::Paragraph;

    let text = "```rust\nfn main() {\n    │ keep\n}\n```";
    let lines = markdown::render(&text, WIDTH);
    let area = Rect::new(0, 0, WIDTH, lines.len() as u16);
    let mut buf = Buffer::empty(area);
    for (y, line) in lines.iter().enumerate() {
        Paragraph::new(line.clone()).render(
            Rect {
                y: y as u16,
                height: 1,
                ..area
            },
            &mut buf,
        );
    }
    // A content rail painted in the former border color remains selectable.
    let rail = (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| (x, y)))
        .find(|&at| buf.cell(at).is_some_and(|cell| cell.symbol() == "│"))
        .unwrap();
    buf.cell_mut(rail)
        .unwrap()
        .set_style(ratatui::style::Style::default().fg(theme::md_fence_border()));
    let mut app = App::default();
    app.view.selection_region.area = area;
    app.selection.region = Some(Selection {
        owner: RegionId::Main,
        anchor: (0, 0),
        head: (area.right() - 1, i32::from(area.bottom() - 1)),
        pending_copy: false,
        edge_scroll: 0,
        scroll_target: ScrollTarget::Transcript,
        table_cell: None,
        text: String::new(),
    });
    let copied = region::extract(&buf, &region::spans(&app, &buf, area));
    // The content rail copies even when its color matches the former border.
    assert_eq!(copied.matches('│').count(), 1);
    assert!(copied.contains("fn main() {"));
}

#[test]
fn copying_the_warnings_box_skips_its_warning_colored_frame() {
    use agere_tui::ui::theme;
    use ratatui::prelude::Widget;
    use ratatui::widgets::Paragraph;

    let text = "- first warning\n- second warning";
    let lines = markdown::framed(text, 40, "Warnings", theme::warning(), |_| false);
    let area = Rect::new(0, 0, 40, lines.len() as u16);
    let mut buf = Buffer::empty(area);
    for (y, line) in lines.lines().iter().enumerate() {
        let row = Rect {
            y: y as u16,
            height: 1,
            ..area
        };
        Paragraph::new(line.clone()).render(row, &mut buf);
    }
    let mut app = App::default();
    app.view.selection_region.area = area;
    app.selection.region = Some(Selection {
        owner: RegionId::Main,
        anchor: (0, 0),
        head: (area.right() - 1, i32::from(area.bottom() - 1)),
        pending_copy: false,
        edge_scroll: 0,
        scroll_target: ScrollTarget::Transcript,
        table_cell: None,
        text: String::new(),
    });
    let spans = region::spans(&app, &buf, area);
    assert!(
        spans.iter().all(|&(_, x0, x1)| x0 >= 2 && x1 < 38),
        "{spans:?}"
    );
    assert_eq!(
        region::extract(&buf, &spans),
        "• first warning\n• second warning"
    );
}

#[test]
fn copying_a_warning_row_keeps_its_box_glyphs() {
    use agere_tui::ui::theme;
    use ratatui::prelude::Widget;
    use ratatui::style::Style;
    use ratatui::text::{Line, Span};
    use ratatui::widgets::Paragraph;

    let style = Style::default().fg(theme::warning());
    let row = Line::from(vec![Span::styled("⚠ tree │ a │", style)]);
    let area = Rect::new(0, 0, 40, 1);
    let mut buf = Buffer::empty(area);
    Paragraph::new(row).render(area, &mut buf);
    let mut app = App::default();
    app.view.selection_region.area = area;
    app.selection.region = Some(Selection {
        owner: RegionId::Main,
        anchor: (0, 0),
        head: (area.right() - 1, 0),
        pending_copy: false,
        edge_scroll: 0,
        scroll_target: ScrollTarget::Transcript,
        table_cell: None,
        text: String::new(),
    });
    let copied = region::extract(&buf, &region::spans(&app, &buf, area));
    assert_eq!(copied, "⚠ tree │ a │");
}

#[test]
fn bare_and_labelled_fences_render_without_labels_at_any_width() {
    for width in [16, WIDTH] {
        for text in ["```\nx\n```", "```typescript\nx\n```"] {
            let rows: Vec<String> = markdown::render(text, width)
                .iter()
                .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
                .collect();
            assert!(rows.iter().any(|row| row == "  x"));
            assert!(
                rows.iter()
                    .all(|row| !row.contains("typescript") && !row.contains('┌'))
            );
        }
    }
}

#[test]
fn a_narrow_fence_renders_bare() {
    // Narrow code still wraps without adding a frame.
    let rows: Vec<String> = markdown::render("```rust\nlet x = 1;\n```", 6)
        .iter()
        .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
        .collect();
    assert!(
        rows.iter()
            .all(|row| { !row.contains('│') && !row.contains('┌') && !row.contains('└') })
    );
    assert!(rows.iter().any(|row| row.contains("let")));
}

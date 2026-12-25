use super::*;

#[test]
fn capped_height_counts_like_the_full_layout_up_to_the_cap() {
    let bodies = [
        "",
        "one line",
        "a\n\nb\n",
        "a long sentence that wraps over several rows of a narrow composer box",
        "tabs\tand\twide 日本語 text\nthen a second line that also wraps around",
    ];
    for body in bodies {
        for marker in ["> ", "! "] {
            for width in [1, 4, 12, 40] {
                let full = ComposerLayout::new(body, marker, 0, width).height();
                for cap in [1, 2, 3, 5, u16::MAX] {
                    let capped = capped_height(body, marker, width, cap);
                    assert_eq!(
                        capped,
                        full.min(cap),
                        "{body:?} {marker:?} w={width} cap={cap}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_full_row_moves_the_caret_to_the_next_row_and_trailing_spaces_stay_visible() {
    // At width 7, `> ` and the right margin leave 4 text columns.
    fn typed(body: &str) -> (Vec<&str>, (usize, usize)) {
        let layout = ComposerLayout::new(body, "> ", body.len(), 7);
        let rows = layout.rows().map(|row| row.text).collect();
        (rows, layout.position())
    }
    assert_eq!(typed("abad"), (vec!["abad", ""], (1, 0)));
    assert_eq!(typed("abad   "), (vec!["abad", "   "], (1, 3)));
    assert_eq!(typed("abad   x"), (vec!["abad", "x"], (1, 1)));
    assert_eq!(typed("ab cd"), (vec!["ab", "cd"], (1, 2)));
    // Each space typed at a row's end moves the caret one cell.
    for spaces in 1..=7 {
        let body = format!("ab{}", " ".repeat(spaces));
        let (row, column) = typed(&body).1;
        assert_eq!(row * 4 + column, body.len(), "{body:?}");
    }
    // A caret on a hidden break space shows at the next row's start.
    assert_eq!(
        ComposerLayout::new("abad   x", "> ", 5, 7).position(),
        (1, 0)
    );
    // Down from a full last row stops on the caret's row instead of leaving the field.
    let layout = ComposerLayout::new("abad", "> ", 1, 7);
    assert_eq!(layout.vertical_offset(true), (4, true));
}

#[test]
fn up_and_down_stop_on_the_caret_row_and_keep_their_column() {
    // At width 7, 4 text columns: `abad` fills its row.
    let layout = ComposerLayout::new("abad\nxy", "> ", 7, 7);
    assert_eq!(layout.vertical_move(false, None, false), (4, true));
    // Normal mode never rests past a line's end, so it passes over that row,
    // and from a full last line Down reaches the field's edge.
    assert_eq!(layout.vertical_move(false, None, true), (2, true));
    let layout = ComposerLayout::new("abad\nxy", "> ", 1, 7);
    assert_eq!(layout.vertical_move(true, None, true), (6, true));
    let layout = ComposerLayout::new("abad", "> ", 1, 7);
    assert_eq!(layout.vertical_move(true, None, true), (4, false));
    let layout = ComposerLayout::new("abad\nxy", "> ", 4, 7);
    assert_eq!(layout.vertical_move(false, Some(2), false), (2, true));
    assert_eq!(layout.vertical_move(true, Some(2), false), (7, true));
}

#[test]
fn oversized_glyph_after_wrap_space_clears_hung_whitespace() {
    // At width 4, `> ` and the right margin leave 1 text column; `日` (width 2) exceeds it.
    let layout = ComposerLayout::new("a 日 ", "> ", "a 日 ".len(), 4);
    let rows: Vec<&str> = layout.rows().map(|row| row.text).collect();
    assert!(!rows.iter().any(|row| row.contains('日')), "{rows:?}");
}

#[test]
fn cjk_wraps_between_ideographs_while_keeping_english_and_punctuation_attached() {
    // At width 13, `> ` and the right margin leave 10 text columns.
    let rows_of = |body: &str, width: u16| -> Vec<String> {
        ComposerLayout::new(body, "> ", body.len(), width)
            .rows()
            .map(|row| row.text.to_owned())
            .collect()
    };
    assert_eq!(rows_of("We can’t", 10), vec!["We", "can’t"]);
    assert_eq!(rows_of("foo don’t", 11), vec!["foo", "don’t"]);
    assert_eq!(rows_of("你好〈世界〉", 9), vec!["你好", "〈世", "界〉"]);
    assert_eq!(rows_of("hello 你好世界", 13), vec!["hello 你好", "世界"]);
    assert_eq!(rows_of("你好世界。", 13), vec!["你好世界。", ""]);
    assert_eq!(rows_of("你好世界！再见", 13), vec!["你好世界！", "再见"]);
    assert_eq!(rows_of("你好（世界）", 9), vec!["你好", "（世", "界）"]);
    assert_eq!(rows_of("你好（世界）", 11), vec!["你好（世", "界）"]);
    assert_eq!(
        rows_of("中文English混排", 13),
        vec!["中文", "English混", "排"]
    );
    for body in [
        "hello 你好世界，测试一下！",
        "中文English混排（括号测试）",
        "「引用」内容\n第二行日本語テスト",
    ] {
        for width in [4, 8, 13, 24] {
            let full = ComposerLayout::new(body, "> ", 0, width).height();
            for cap in [1, 2, 4, u16::MAX] {
                assert_eq!(
                    capped_height(body, "> ", width, cap),
                    full.min(cap),
                    "{body:?} w={width} cap={cap}"
                );
            }
        }
    }
}

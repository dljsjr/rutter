use rutter::sessions_output::SessionRow;
use rutter::summary::SessionSummary;

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

// Spaces at the end of a line are hard to see, so a snapshot about whitespace
// holds the escaped text.
fn escaped(text: &str) -> String {
    format!("{text:?}")
}

fn render(summaries: &[SessionSummary], total: usize) -> String {
    let rows: Vec<_> = summaries.iter().cloned().map(SessionRow::from).collect();
    rutter::sessions_output::render(&rows, total)
}

#[test]
fn no_rows_print_the_empty_summary_line() {
    insta::assert_snapshot!(marked_end(render(&[], 0)));
}

fn row(id: &str) -> SessionSummary {
    SessionSummary {
        session_id: format!("session-{id}"),
        started: "2026-01-01T09:00:00.000Z".into(),
        cwd: "/proj".into(),
        name: None,
        last_activity: "2026-01-02T09:00:00.000Z".into(),
        last_entry_id: format!("entry-{id}"),
        user_messages: 2,
        assistant_messages: 1,
        first_user_text: Some("Hello there.".into()),
    }
}

#[test]
fn one_row_prints_its_lines_and_the_singular_summary() {
    insta::assert_snapshot!(marked_end(render(&[row("a")], 1)));
}

#[test]
fn two_rows_are_numbered_in_order_with_a_blank_line_after_each() {
    insta::assert_snapshot!(marked_end(render(&[row("a"), row("b")], 2)));
}

#[test]
fn fewer_rows_than_total_print_the_limit_summary() {
    let output = render(&[row("a")], 87);
    insta::assert_snapshot!(marked_end(output));
}

#[test]
fn name_line_appears_between_counts_and_snippet_when_session_has_a_name() {
    let mut named = row("a");
    named.name = Some("Garden plans".into());
    insta::assert_snapshot!(marked_end(render(&[named], 1)));
}

#[test]
fn session_without_a_user_message_prints_the_placeholder() {
    let mut silent = row("a");
    silent.first_user_text = None;
    insta::assert_snapshot!(marked_end(render(&[silent], 1)));
}

#[test]
fn long_first_user_text_is_cut_at_160_characters_with_an_ellipsis() {
    let mut long = row("a");
    long.first_user_text = Some("x".repeat(200));
    insta::assert_snapshot!(marked_end(render(&[long], 1)));
}

#[test]
fn whitespace_and_newlines_in_the_first_user_text_collapse_to_single_spaces() {
    let mut spaced = row("a");
    spaced.first_user_text = Some("  Amber\n\n garden\t plans \n".into());
    insta::assert_snapshot!(escaped(&render(&[spaced], 1)));
}

#[test]
fn fixture_sessions_render_as_the_specification_shows() {
    let first = SessionSummary {
        session_id: "aaaaaaaa-0000-4000-8000-000000000001".into(),
        started: "2026-01-01T09:00:00.000Z".into(),
        cwd: "/Users/me/proj/a".into(),
        name: None,
        last_activity: "2026-01-02T09:01:05.000Z".into(),
        last_entry_id: "a15".into(),
        user_messages: 5,
        assistant_messages: 3,
        first_user_text: Some("Amber garden plans grow.".into()),
    };
    let second = SessionSummary {
        session_id: "bbbbbbbb-0000-4000-8000-000000000002".into(),
        started: "2026-01-02T09:00:00.000Z".into(),
        cwd: "/Users/me/proj/b".into(),
        name: None,
        last_activity: "2026-01-02T09:00:13.000Z".into(),
        last_entry_id: "b13".into(),
        user_messages: 3,
        assistant_messages: 5,
        first_user_text: Some("Shared ORCHARD meadow.".into()),
    };
    insta::assert_snapshot!(marked_end(render(&[first, second], 2)));
}

#[test]
fn row_serializes_its_fields_in_order_with_the_first_user_snippet_built_once() {
    let mut named = row("a");
    named.name = Some("Garden plans".into());
    named.first_user_text = Some("  Amber\n garden ".into());
    let row = SessionRow::from(named);
    insta::assert_snapshot!(serde_json::to_string(&row).unwrap());
}

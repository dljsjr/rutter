use rutter::sessions_output::SessionRow;
use rutter::summary::SessionSummary;

fn render(summaries: &[SessionSummary], total: usize) -> String {
    let rows: Vec<_> = summaries.iter().cloned().map(SessionRow::from).collect();
    rutter::sessions_output::render(&rows, total)
}

#[test]
fn no_rows_print_the_empty_summary_line() {
    assert_eq!(render(&[], 0), "No sessions with entries.\n");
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
    assert_eq!(
        render(&[row("a")], 1),
        "1. 2026-01-02T09:00:00.000Z  session session-a  last entry entry-a\n    started 2026-01-01T09:00:00.000Z  cwd /proj  user 2  assistant 1\n    Hello there.\n\n1 session with entries.\n"
    );
}

#[test]
fn two_rows_are_numbered_in_order_with_a_blank_line_after_each() {
    assert_eq!(
        render(&[row("a"), row("b")], 2),
        "1. 2026-01-02T09:00:00.000Z  session session-a  last entry entry-a\n    started 2026-01-01T09:00:00.000Z  cwd /proj  user 2  assistant 1\n    Hello there.\n\n2. 2026-01-02T09:00:00.000Z  session session-b  last entry entry-b\n    started 2026-01-01T09:00:00.000Z  cwd /proj  user 2  assistant 1\n    Hello there.\n\n2 sessions with entries.\n"
    );
}

#[test]
fn fewer_rows_than_total_print_the_limit_summary() {
    let output = render(&[row("a")], 87);
    assert!(
        output.ends_with("\n\nShowing 1 of 87 sessions with entries.\n"),
        "{output}"
    );
}

#[test]
fn name_line_appears_between_counts_and_snippet_when_session_has_a_name() {
    let mut named = row("a");
    named.name = Some("Garden plans".into());
    assert_eq!(
        render(&[named], 1),
        "1. 2026-01-02T09:00:00.000Z  session session-a  last entry entry-a\n    started 2026-01-01T09:00:00.000Z  cwd /proj  user 2  assistant 1\n    name: Garden plans\n    Hello there.\n\n1 session with entries.\n"
    );
}

#[test]
fn session_without_a_user_message_prints_the_placeholder() {
    let mut silent = row("a");
    silent.first_user_text = None;
    assert!(render(&[silent], 1).contains("assistant 1\n    [No user message.]\n\n"),);
}

#[test]
fn long_first_user_text_is_cut_at_160_characters_with_an_ellipsis() {
    let mut long = row("a");
    long.first_user_text = Some("x".repeat(200));
    let expected = format!("    {}…\n\n", "x".repeat(160));
    assert!(render(&[long], 1).contains(&expected));
}

#[test]
fn whitespace_and_newlines_in_the_first_user_text_collapse_to_single_spaces() {
    let mut spaced = row("a");
    spaced.first_user_text = Some("  Amber\n\n garden\t plans \n".into());
    assert!(render(&[spaced], 1).contains("assistant 1\n     Amber garden plans \n\n"));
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
    assert_eq!(
        render(&[first, second], 2),
        "1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15\n    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 5  assistant 3\n    Amber garden plans grow.\n\n2. 2026-01-02T09:00:13.000Z  session bbbbbbbb-0000-4000-8000-000000000002  last entry b13\n    started 2026-01-02T09:00:00.000Z  cwd /Users/me/proj/b  user 3  assistant 5\n    Shared ORCHARD meadow.\n\n2 sessions with entries.\n"
    );
}

#[test]
fn row_serializes_its_fields_in_order_with_the_first_user_snippet_built_once() {
    let mut named = row("a");
    named.name = Some("Garden plans".into());
    named.first_user_text = Some("  Amber\n garden ".into());
    assert_eq!(
        serde_json::to_string(&SessionRow::from(named)).unwrap(),
        "{\"session_id\":\"session-a\",\"last_activity\":\"2026-01-02T09:00:00.000Z\",\"last_entry_id\":\"entry-a\",\"started\":\"2026-01-01T09:00:00.000Z\",\"cwd\":\"/proj\",\"name\":\"Garden plans\",\"user_messages\":2,\"assistant_messages\":1,\"first_user_snippet\":\" Amber garden \"}"
    );
}

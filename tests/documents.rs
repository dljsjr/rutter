//! Snapshots of one JSON and one TOON document for each command. They pin the
//! keys, their order and the layout that agents parse. Tests of behavior check
//! the fields of the documents instead.

mod common;

const SESSIONS: &str = "fixtures/sessions";

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

fn document(args: &[&str], format: &str) -> String {
    let output = common::scrubbed_command()
        .args(args)
        .args(["--format", format])
        .assert()
        .success()
        .stderr("");
    marked_end(String::from_utf8(output.get_output().stdout.clone()).unwrap())
}

fn snapshot_both(name: &str, args: &[&str]) {
    for format in ["json", "toon"] {
        let mut settings = insta::Settings::clone_current();
        settings.set_description(format!("rutter {} --format {format}", args.join(" ")));
        settings.bind(|| {
            insta::assert_snapshot!(format!("{name}_{format}"), document(args, format));
        });
    }
}

#[test]
fn search_documents_keep_their_schema() {
    snapshot_both(
        "search",
        &[
            "--root",
            SESSIONS,
            "search",
            "--keyword",
            "harbor",
            "--limit",
            "2",
        ],
    );
}

#[test]
fn sessions_documents_keep_their_schema() {
    snapshot_both(
        "sessions",
        &["--root", SESSIONS, "sessions", "--limit", "1"],
    );
}

#[test]
fn show_documents_keep_their_schema_with_a_boundary_before_the_blocks_of_an_entry() {
    snapshot_both(
        "show",
        &[
            "--root",
            SESSIONS,
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a13",
            "--before",
            "1",
            "--after",
            "0",
        ],
    );
}

#[test]
fn tools_documents_keep_their_schema() {
    snapshot_both(
        "tools",
        &[
            "--harness",
            "pi",
            "--root",
            "fixtures/tools/pi",
            "tools",
            "--limit",
            "2",
        ],
    );
}

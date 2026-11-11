use assert_cmd::Command;

fn search(keyword: &str) -> String {
    let output = Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args(["--dir", "fixtures/sessions", "search", "--keyword", keyword])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn limit_keeps_two_hits_and_reports_the_total() {
    let output = Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args([
            "--dir",
            "fixtures/sessions",
            "search",
            "--keyword",
            "garden",
            "--limit",
            "2",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        2
    );
    assert!(text.ends_with("Showing 2 of 4 matches in user, assistant.\n"));
}

#[test]
fn every_query_term_must_match_the_same_block() {
    let output = search("shared garden");
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        1
    );
    assert!(output.contains("  entry a2  "));
    assert!(output.ends_with("1 match in user, assistant.\n"));
}

#[test]
fn repeated_terms_produce_the_same_output() {
    assert_eq!(search("garden garden"), search("garden"));
}

#[test]
fn equal_score_and_timestamp_hits_are_ordered_by_session_id() {
    let output = search("twin harbor");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("session aaaaaaaa-0000-4000-8000-000000000001  entry a13"));
    assert!(entries[1].contains("session bbbbbbbb-0000-4000-8000-000000000002  entry b3"));
}

#[test]
fn equal_score_hits_in_one_session_are_newest_first() {
    let output = search("echo valley");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("  entry a15  "));
    assert!(entries[1].contains("  entry a14  "));
}

#[test]
fn orchard_matches_lowercase_and_uppercase_blocks() {
    let output = search("orchard");
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        2
    );
    assert!(output.contains("  entry a5  "));
    assert!(output.contains("  entry b1  "));
}

#[test]
fn fullwidth_queries_match_and_snippet_starts_at_original_text() {
    for keyword in ["fullwidth", "ＦＵＬＬＷＩＤＴＨ"] {
        let output = search(keyword);
        assert_eq!(
            output
                .lines()
                .filter(|line| line.contains("  entry "))
                .count(),
            1
        );
        assert!(output.contains("  entry a5  "));
        assert!(output.contains("\n    Shared orchard ＦＵＬＬＷＩＤＴＨ.\n"));
    }
}

#[test]
fn unicode_case_variants_find_ecole() {
    for keyword in ["école", "ÉCOLE"] {
        let output = search(keyword);
        assert_eq!(
            output
                .lines()
                .filter(|line| line.contains("  entry "))
                .count(),
            1
        );
        assert!(output.contains("  entry b6  "));
    }
}

#[test]
fn long_lighthouse_snippet_has_ellipses_at_both_ends() {
    let output = search("lighthouse");
    assert!(output.contains("  entry b5  "));
    let snippet = output
        .lines()
        .find(|line| line.starts_with("    "))
        .unwrap();
    assert!(snippet.starts_with("    …"));
    assert!(snippet.ends_with('…'));
    assert!(snippet.contains("lighthouse"));
}

#[test]
fn excluded_marker_words_produce_no_matches() {
    for marker in [
        "markertoolresult",
        "markerthinking",
        "markertoolcall",
        "markersystem",
        "markerbash",
        "markercustommessage",
        "markercustom",
        "markercompaction",
        "markerbranchsummary",
        "markersubagent",
        "markeroldsubagent",
    ] {
        assert_eq!(
            search(marker),
            "No matches in user, assistant.\n",
            "{marker}"
        );
    }
}

#[test]
fn first_hit_line_has_exact_fields_and_two_decimal_score() {
    use predicates::prelude::*;
    let output = search("shared garden");
    let line = output.lines().next().unwrap();
    let pattern = predicate::str::is_match(r"^1\. 2026-01-01T09:00:02\.000Z  user  session aaaaaaaa-0000-4000-8000-000000000001  entry a2  score [0-9]+\.[0-9]{2}$").unwrap();
    assert!(pattern.eval(line), "{line}");
}

#[test]
fn empty_root_reports_the_directory_and_exits_one() {
    let root = tempfile::tempdir().unwrap();
    let output = Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .arg("--dir")
        .arg(root.path())
        .args(["search", "--keyword", "garden"])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        format!("no session files under {}\n", root.path().display())
    );
}

#[test]
fn missing_duckdb_reports_path_and_exits_one() {
    use predicates::prelude::*;
    let empty_path = tempfile::tempdir().unwrap();
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .env("PATH", empty_path.path())
        .args([
            "--dir",
            "fixtures/sessions",
            "search",
            "--keyword",
            "garden",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("duckdb").and(predicate::str::contains("PATH")));
}

#[cfg(unix)]
#[test]
fn failing_duckdb_reports_its_stderr_and_exits_one() {
    use predicates::prelude::*;
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("duckdb");
    std::fs::write(
        &program,
        "#!/bin/sh\necho fake-duckdb-failure >&2\nexit 9\n",
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .env("PATH", directory.path())
        .args([
            "--dir",
            "fixtures/sessions",
            "search",
            "--keyword",
            "garden",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("fake-duckdb-failure"));
}

#[test]
fn equal_hits_in_one_session_are_ordered_by_entry_id() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("plain.jsonl"), concat!(
        "{\"type\":\"message\",\"id\":\"z\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"user\",\"content\":\"same text\"}}\n",
        "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"user\",\"content\":\"same text\"}}\n"
    )).unwrap();
    let output = Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .arg("--dir")
        .arg(root.path())
        .args(["search", "--keyword", "same"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    let entries: Vec<_> = text
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("session plain  entry a  "));
    assert!(entries[1].contains("session plain  entry z  "));
}

#[test]
fn garden_hits_are_ordered_by_score_then_newest_timestamp() {
    let output = search("garden");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 4);
    for (line, entry) in entries.iter().zip(["a4", "a2", "a3", "a1"]) {
        assert!(line.contains(&format!("  entry {entry}  ")), "{line}");
    }
    assert!(output.ends_with("4 matches in user, assistant.\n"));
}

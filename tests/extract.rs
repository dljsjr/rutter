use rutter::block::{Kind, TextBlock};
use rutter::extract::text_blocks;
use std::path::Path;

fn sorted(mut blocks: Vec<TextBlock>) -> Vec<TextBlock> {
    blocks.sort_by(|a, b| {
        (&a.session_id, &a.entry_id, &a.text).cmp(&(&b.session_id, &b.entry_id, &b.text))
    });
    blocks
}

#[test]
fn fixture_blocks_match_the_documented_table() {
    use Kind::{Assistant as A, User as U};
    let a = "aaaaaaaa-0000-4000-8000-000000000001";
    let b = "bbbbbbbb-0000-4000-8000-000000000002";
    let expected = [
        (a, "a1", "2026-01-01T09:00:01.000Z", U, "Amber garden plans grow."),
        (a, "a1", "2026-01-01T09:00:01.000Z", U, "Shared lantern river."),
        (a, "a2", "2026-01-01T09:00:02.000Z", U, "Shared garden bridge."),
        (a, "a3", "2026-01-01T09:00:03.000Z", A, "Bright garden lantern."),
        (a, "a4", "2026-01-01T09:00:04.000Z", A, "Silver river stones."),
        (a, "a4", "2026-01-01T09:00:04.000Z", A, "Golden garden leaves."),
        (a, "a5", "2026-01-01T09:00:05.000Z", A, "Shared orchard ＦＵＬＬＷＩＤＴＨ."),
        (a, "a13", "2026-01-02T09:00:03.000Z", U, "Twin harbor signal."),
        (a, "a14", "2026-01-02T09:01:04.000Z", U, "Echo valley signal."),
        (a, "a15", "2026-01-02T09:01:05.000Z", U, "Echo valley signal."),
        (b, "b1", "2026-01-02T09:00:01.000Z", U, "Shared ORCHARD meadow."),
        (b, "b2", "2026-01-02T09:00:02.000Z", A, "Quiet meadow river."),
        (b, "b3", "2026-01-02T09:00:03.000Z", U, "Twin harbor signal."),
        (b, "b5", "2026-01-02T09:00:05.000Z", A, "A quiet path follows the coast above the water. Every morning the keeper walks past the wooden gate and checks the weather. Seabirds circle the rocks while the tide covers the sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward through the old stone tower. From the top, the keeper can see green fields beyond the cliffs and distant sails on the horizon. By evening the lamps in the village reflect on the calm water, and the path is empty again."),
        (b, "b6", "2026-01-02T09:00:06.000Z", U, "Visit the ÉCOLE today."),
    ].into_iter().map(|(session, entry, timestamp, kind, text)| TextBlock {
        session_id: session.into(), entry_id: entry.into(), timestamp: timestamp.into(), kind, text: text.into()
    }).collect();
    assert_eq!(
        sorted(text_blocks(Path::new("fixtures/sessions")).unwrap()),
        sorted(expected)
    );
}

#[test]
fn extracts_list_form_content() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks
            .iter()
            .any(|b| b.entry_id == "a1" && b.text == "Amber garden plans grow.")
    );
}

#[test]
fn drops_empty_text_from_b4() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(!blocks.iter().any(|b| b.entry_id == "b4"));
}

#[test]
fn list_elements_must_have_text_type() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("s.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"assistant","content":[{"type":"thinking","text":"secret"},{"type":"text","text":"visible"}]}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].text, "visible");
}

#[test]
fn text_after_a_list_element_without_text_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("s.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hidden"},{"type":"text","text":"visible"}]}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].text, "visible");
}

#[test]
fn two_blocks_from_one_entry_are_kept() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let mut texts: Vec<_> = blocks
        .iter()
        .filter(|b| b.entry_id == "a4")
        .map(|b| b.text.as_str())
        .collect();
    texts.sort();
    assert_eq!(texts, ["Golden garden leaves.", "Silver river stones."]);
}

#[test]
fn no_block_contains_a_marker_word() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(blocks.iter().all(|b| !b.text.contains("marker")));
}

#[test]
fn neither_subagent_transcript_is_read() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks
            .iter()
            .all(|b| !b.text.contains("markersubagent") && !b.text.contains("markeroldsubagent"))
    );
}

#[test]
fn cutoff_last_line_is_skipped() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(!blocks.iter().any(|b| b.entry_id.starts_with("cut")));
    assert!(blocks.iter().any(|b| b.entry_id == "a15"));
}

#[test]
fn missing_entry_id_or_timestamp_becomes_an_empty_string() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("session.jsonl"),
        concat!(
            "{\"type\":\"message\",\"timestamp\":\"time\",\"message\":{\"role\":\"user\",\"content\":\"no id\"}}\n",
            "{\"type\":\"message\",\"id\":\"entry\",\"message\":{\"role\":\"assistant\",\"content\":\"no time\"}}\n"
        ),
    ).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 2);
    assert!(blocks.iter().any(|block| block.text == "no id"
        && block.entry_id.is_empty()
        && block.timestamp == "time"));
    assert!(blocks.iter().any(|block| block.text == "no time"
        && block.entry_id == "entry"
        && block.timestamp.is_empty()));
}

#[test]
fn filename_without_underscore_is_the_session_id() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("whole-name.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"user","content":"hello"}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].session_id, "whole-name");
}

fn copy_tree(source: &Path, target: &Path) {
    std::fs::create_dir_all(target).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = target.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn root_with_space_and_quote_returns_same_blocks() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("session's root");
    copy_tree(Path::new("fixtures/sessions"), &root);
    assert_eq!(
        sorted(text_blocks(&root).unwrap()),
        sorted(text_blocks(Path::new("fixtures/sessions")).unwrap())
    );
}

#[test]
fn empty_directory_error_names_directory() {
    let root = tempfile::tempdir().unwrap();
    let error = text_blocks(root.path()).unwrap_err().to_string();
    assert_eq!(
        error,
        format!("no session files under {}", root.path().display())
    );
}

#[test]
fn missing_root_reports_no_session_files_under_the_given_path() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("missing");
    let error = text_blocks(&root).unwrap_err().to_string();
    assert_eq!(error, format!("no session files under {}", root.display()));
}

#[test]
fn directory_with_folders_but_no_jsonl_error_names_directory() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    std::fs::write(root.path().join("project/not-a-session.txt"), "x").unwrap();
    let error = text_blocks(root.path()).unwrap_err().to_string();
    assert_eq!(
        error,
        format!("no session files under {}", root.path().display())
    );
}

#[test]
fn extracts_string_form_content() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks.iter().any(|b| b.entry_id == "a2"
            && b.kind == Kind::User
            && b.text == "Shared garden bridge.")
    );
}

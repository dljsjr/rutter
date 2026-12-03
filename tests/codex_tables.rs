use std::path::Path;

use rutter::block::Kind;
use rutter::harness::{EntryKind, FileRead, Harness, Role, Row, SessionRow, Tool};
use rutter::scope::{Location, SessionFile, Source, list_nested};

#[derive(Debug, PartialEq, Eq)]
struct EntryRow {
    id: String,
    parent_id: Option<String>,
    kind: String,
}

#[derive(Debug, PartialEq, Eq)]
struct BlockRow {
    entry: String,
    timestamp: String,
    ordinal: u32,
    kind: Kind,
    text: String,
    tool: Option<ToolMark>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ToolMark {
    Call { id: String, name: String },
    Result { call_id: String, error: bool },
}

struct FileRows {
    file: SessionFile,
    entries: Vec<EntryRow>,
    blocks: Vec<BlockRow>,
    session: Option<SessionRow>,
}

fn read(file: SessionFile) -> FileRows {
    let mut entries = Vec::new();
    let mut blocks = Vec::new();
    let FileRead::Read { session } = Harness::Codex
        .read(&file.path, |row| match row {
            Row::Entry(entry) => entries.push(EntryRow {
                id: entry.id.to_owned(),
                parent_id: entry.parent_id.map(str::to_owned),
                kind: format!("{:?}", entry.kind),
            }),
            Row::Block(block) => blocks.push(BlockRow {
                entry: block.entry_id.to_owned(),
                timestamp: block.timestamp.to_owned(),
                ordinal: block.ordinal,
                kind: block.kind,
                text: block.text.to_owned(),
                tool: block.tool.map(|tool| match tool {
                    Tool::Call { id, name } => ToolMark::Call {
                        id: id.to_owned(),
                        name: name.to_owned(),
                    },
                    Tool::Result { call_id, error } => ToolMark::Result {
                        call_id: call_id.to_owned(),
                        error,
                    },
                }),
            }),
        })
        .unwrap()
    else {
        panic!("missing {}", file.path.display())
    };
    FileRows {
        file,
        entries,
        blocks,
        session,
    }
}

fn home() -> &'static Path {
    Path::new("fixtures/codex")
}

fn fixtures() -> Vec<FileRows> {
    list_nested(&Source {
        harness: Harness::Codex,
        location: Location::Root(home().to_path_buf()),
    })
    .unwrap()
    .into_iter()
    .map(read)
    .collect()
}

/// The rows of one table of the fixture README, cell by cell. A cell writes
/// a line break as `<br>` and a pipe as `\|`.
fn table(section: &str) -> Vec<Vec<String>> {
    let readme = std::fs::read_to_string(home().join("README.md")).unwrap();
    let section = readme
        .split(&format!("\n## {section}\n"))
        .nth(1)
        .unwrap_or_else(|| panic!("no section {section}"))
        .split("\n## ")
        .next()
        .unwrap();
    section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            line.trim_matches('|')
                .replace("\\|", "\u{0}")
                .split(" | ")
                .map(|cell| {
                    cell.trim()
                        .trim_matches('`')
                        .replace('\u{0}', "|")
                        .replace("<br>", "\n")
                })
                .collect()
        })
        .collect()
}

#[test]
fn all_blocks_of_the_fixtures_are_the_ones_the_readme_lists() {
    let expected: Vec<[String; 5]> = table("Searchable blocks")
        .into_iter()
        .map(|cells| {
            let [session, entry, timestamp, kind, _, text] = &cells[..] else {
                panic!("invalid row {cells:?}");
            };
            [session, entry, timestamp, kind, text].map(String::to_owned)
        })
        .collect();
    let actual: Vec<[String; 5]> = fixtures()
        .iter()
        .flat_map(|rows| {
            rows.blocks.iter().map(|block| {
                [
                    rows.file.session_id.clone(),
                    block.entry.clone(),
                    block.timestamp.clone(),
                    block.kind.to_string(),
                    block.text.clone(),
                ]
            })
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn all_tool_marks_of_the_fixtures_are_the_ones_the_readme_lists() {
    let expected: Vec<[String; 7]> = table("Tool calls and results")
        .into_iter()
        .map(|cells| {
            <[String; 7]>::try_from(cells).unwrap_or_else(|cells| panic!("invalid row {cells:?}"))
        })
        .collect();
    let mut actual = Vec::new();
    for rows in fixtures() {
        let mut names = std::collections::HashMap::new();
        for block in &rows.blocks {
            let (call_id, tool, error) = match &block.tool {
                Some(ToolMark::Call { id, name }) => {
                    names.insert(id.clone(), name.clone());
                    (id.clone(), name.clone(), "-".to_owned())
                }
                Some(ToolMark::Result { call_id, error }) => (
                    call_id.clone(),
                    names.get(call_id).cloned().unwrap_or_else(|| "-".into()),
                    error.to_string(),
                ),
                None => continue,
            };
            actual.push([
                rows.file.session_id.clone(),
                block.entry.clone(),
                block.timestamp.clone(),
                block.ordinal.to_string(),
                call_id,
                tool,
                error,
            ]);
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn every_entry_has_the_entry_before_it_in_its_file_as_its_parent() {
    for rows in fixtures() {
        let ids: Vec<&str> = rows.entries.iter().map(|entry| entry.id.as_str()).collect();
        let parents: Vec<Option<&str>> = rows
            .entries
            .iter()
            .map(|entry| entry.parent_id.as_deref())
            .collect();
        let expected: Vec<Option<&str>> = std::iter::once(None)
            .chain(ids.iter().copied().map(Some))
            .take(ids.len())
            .collect();
        assert_eq!(parents, expected, "{}", rows.file.session_id);
    }
}

#[test]
fn user_entries_hold_a_user_block_and_assistant_entries_assistant_text_thinking_or_calls() {
    for rows in fixtures() {
        for entry in &rows.entries {
            let kinds: Vec<Kind> = rows
                .blocks
                .iter()
                .filter(|block| block.entry == entry.id)
                .map(|block| block.kind)
                .collect();
            let expected = if kinds.contains(&Kind::User) {
                format!("{:?}", EntryKind::Message(Role::User))
            } else if kinds
                .iter()
                .any(|kind| matches!(kind, Kind::Assistant | Kind::Thinking | Kind::ToolCall))
            {
                format!("{:?}", EntryKind::Message(Role::Assistant))
            } else if kinds.is_empty() {
                "Boundary(Compaction { first_kept: None })".to_owned()
            } else {
                format!("{:?}", EntryKind::Other)
            };
            assert_eq!(
                entry.kind, expected,
                "{} {}",
                rows.file.session_id, entry.id
            );
        }
    }
}

#[test]
fn the_compacted_line_is_the_only_compaction_mark() {
    let marks: Vec<(String, String)> = fixtures()
        .into_iter()
        .flat_map(|rows| {
            let session = rows.file.session_id;
            rows.entries
                .into_iter()
                .filter(|entry| entry.kind.starts_with("Boundary"))
                .map(move |entry| (session.clone(), format!("{} {}", entry.id, entry.kind)))
        })
        .collect();
    assert_eq!(
        marks,
        [(
            "01a2136f-7000-7000-8000-000000000014".to_owned(),
            "35 Boundary(Compaction { first_kept: None })".to_owned()
        )]
    );
}

#[test]
fn marker_texts_that_are_not_blocks_are_never_found_and_the_sub_agent_marker_only_in_the_sub_agent()
{
    let rows = fixtures();
    for marker in [
        "markerdeveloper",
        "markertoolsearch",
        "markerlate",
        "markertempfile",
        "markeroldformat",
    ] {
        assert!(
            !rows
                .iter()
                .flat_map(|rows| &rows.blocks)
                .any(|block| block.text.contains(marker)),
            "{marker}"
        );
    }
    let sub_agent: Vec<&str> = rows
        .iter()
        .filter(|rows| {
            rows.blocks
                .iter()
                .any(|block| block.text.contains("markersubagent"))
        })
        .map(|rows| rows.file.session_id.as_str())
        .collect();
    assert_eq!(
        sub_agent,
        ["01a1aa6c-5a40-7000-8000-000000000001/01a1aa6c-6a18-7000-8000-000000000002"]
    );
}

fn first_line(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let text = if path.extension().is_some_and(|extension| extension == "zst") {
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(bytes.as_slice()).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut decoder, &mut text).unwrap();
        text
    } else {
        String::from_utf8(bytes).unwrap()
    };
    text.lines().next().unwrap().to_owned()
}

#[test]
fn each_file_gives_the_start_and_working_directory_of_its_session_meta_and_no_name() {
    for rows in fixtures() {
        let meta: serde_json::Value = serde_json::from_str(&first_line(&rows.file.path)).unwrap();
        assert_eq!(
            rows.session,
            Some(SessionRow {
                started: meta["payload"]["timestamp"].as_str().unwrap().to_owned(),
                cwd: meta["payload"]["cwd"].as_str().unwrap().to_owned(),
                name: None,
            }),
            "{}",
            rows.file.session_id
        );
    }
}

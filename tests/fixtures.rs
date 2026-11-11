use std::fs;
use std::path::Path;

fn files(root: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "jsonl")
        {
            found.push(path);
        }
    }
}

#[test]
fn fixture_lines_are_json_except_one_cutoff_and_markers_are_unique() {
    let markers = [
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
    ];
    let mut counts = [0; 11];
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let mut invalid = 0;
    for path in paths {
        let content = fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = content.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if serde_json::from_str::<serde_json::Value>(line).is_err() {
                invalid += 1;
                assert_eq!(index + 1, lines.len(), "{}", path.display());
            }
            for (count, marker) in counts.iter_mut().zip(markers) {
                if line
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == marker)
                {
                    *count += 1;
                }
            }
        }
    }
    assert_eq!(invalid, 1);
    assert_eq!(counts, [1; 11]);
}

#[test]
fn fixtures_use_session_and_subagent_file_layouts() {
    for path in [
        "fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001.jsonl",
        "fixtures/sessions/--Users-me-proj-b--/2026-01-02T09-00-00-000Z_bbbbbbbb-0000-4000-8000-000000000002.jsonl",
        "fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f.jsonl",
        "fixtures/sessions/--Users-me-proj-b--/subagents/worker/2026-01-04T09-00-00-000Z_dddddddd-0000-4000-8000-000000000004.jsonl",
    ] {
        assert!(Path::new(path).is_file(), "missing {path}");
    }
}

#[test]
fn fixture_entries_have_increasing_timestamps_and_parent_chains() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    for path in paths {
        let content = fs::read_to_string(&path).unwrap();
        let entries: Vec<serde_json::Value> = content
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let header = &entries[0];
        let name = path.file_name().unwrap().to_str().unwrap();
        if let Some((stamp, _)) = name.split_once('_') {
            let header_time = header["timestamp"].as_str().unwrap();
            assert_eq!(
                header_time.replace([':', '.'], "-"),
                stamp,
                "{}",
                path.display()
            );
        }
        let mut previous_time = header["timestamp"].as_str().unwrap();
        let mut previous_id: Option<&str> = None;
        for entry in &entries[1..] {
            let time = entry["timestamp"].as_str().unwrap();
            assert!(
                time > previous_time,
                "{}: {time} after {previous_time}",
                path.display()
            );
            assert_eq!(
                entry["parentId"].as_str(),
                previous_id,
                "{}",
                path.display()
            );
            previous_time = time;
            previous_id = entry["id"].as_str();
        }
    }
}

#[test]
fn fixtures_have_cross_session_ties_and_newest_first_examples() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let mut twins = Vec::new();
    let mut echoes = Vec::new();
    for path in paths {
        if path.components().count() != 4 {
            continue;
        }
        let content = fs::read_to_string(&path).unwrap();
        for entry in content
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        {
            let text = entry
                .pointer("/message/content/0/text")
                .and_then(|v| v.as_str());
            let item = (
                path.clone(),
                entry["timestamp"].as_str().unwrap().to_owned(),
            );
            match text {
                Some("Twin harbor signal.") => twins.push(item),
                Some("Echo valley signal.") => echoes.push(item),
                _ => {}
            }
        }
    }
    assert_eq!(twins.len(), 2);
    assert_ne!(twins[0].0, twins[1].0);
    assert_eq!(twins[0].1, twins[1].1);
    assert_eq!(echoes.len(), 2);
    assert_eq!(echoes[0].0, echoes[1].0);
    assert_ne!(echoes[0].1, echoes[1].1);
}

#[test]
fn system_fixture_has_prompt_sections_and_tool_declaration() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let systems: Vec<_> = paths
        .iter()
        .flat_map(|path| {
            fs::read_to_string(path)
                .unwrap()
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .filter(|entry| {
                    entry.pointer("/message/role").and_then(|v| v.as_str()) == Some("system")
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(systems.len(), 1);
    assert_eq!(systems[0].pointer("/message/content").unwrap(), "");
    assert_eq!(
        systems[0].pointer("/message/sections/preamble").unwrap(),
        "markersystem"
    );
    let tools = systems[0]
        .pointer("/message/toolsAdded")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(tools.len(), 1);
    assert!(tools[0]["name"].is_string());
    assert!(tools[0]["description"].is_string());
    assert!(tools[0]["parameters"].is_object());
}

#[test]
fn assistant_fixture_has_empty_text_beside_tool_call() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let found = paths
        .iter()
        .flat_map(|path| {
            fs::read_to_string(path)
                .unwrap()
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .collect::<Vec<_>>()
        })
        .any(|entry| {
            entry.pointer("/message/role").and_then(|v| v.as_str()) == Some("assistant")
                && entry
                    .pointer("/message/content/0/type")
                    .and_then(|v| v.as_str())
                    == Some("text")
                && entry
                    .pointer("/message/content/0/text")
                    .and_then(|v| v.as_str())
                    == Some("")
                && entry
                    .pointer("/message/content/1/type")
                    .and_then(|v| v.as_str())
                    == Some("toolCall")
        });
    assert!(found);
}

#[test]
fn long_assistant_fixture_has_one_lighthouse_near_the_middle() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let mut texts = Vec::new();
    let mut occurrences = 0;
    for path in paths {
        let content = fs::read_to_string(path).unwrap();
        occurrences += content.matches("lighthouse").count();
        for entry in content
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        {
            if entry.pointer("/message/role").and_then(|v| v.as_str()) == Some("assistant")
                && let Some(text) = entry
                    .pointer("/message/content/0/text")
                    .and_then(|v| v.as_str())
                && text.contains("lighthouse")
            {
                texts.push(text.to_owned());
            }
        }
    }
    assert_eq!(occurrences, 1);
    assert_eq!(texts.len(), 1);
    let text = &texts[0];
    assert!(text.chars().count() > 400);
    let position = text.find("lighthouse").unwrap();
    assert!(position > text.len() / 3 && position < text.len() * 2 / 3);
}

#[test]
fn user_fixture_contains_non_ascii_uppercase_word() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    assert!(
        paths
            .iter()
            .flat_map(|path| fs::read_to_string(path)
                .unwrap()
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .collect::<Vec<_>>())
            .any(
                |entry| entry.pointer("/message/role").and_then(|v| v.as_str()) == Some("user")
                    && entry
                        .pointer("/message/content/0/text")
                        .and_then(|v| v.as_str())
                        == Some("Visit the ÉCOLE today.")
            )
    );
}

#[test]
fn only_twin_entries_share_a_timestamp_across_files() {
    let mut paths = Vec::new();
    files(Path::new("fixtures/sessions"), &mut paths);
    let mut seen = std::collections::HashMap::new();
    for path in paths {
        for entry in fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        {
            let time = entry["timestamp"].as_str().unwrap().to_owned();
            let id = entry["id"].as_str().unwrap().to_owned();
            if let Some(previous) = seen.insert(time.clone(), id.clone()) {
                assert_eq!(time, "2026-01-02T09:00:03.000Z");
                let mut pair = [previous, id];
                pair.sort();
                assert_eq!(pair, ["a13", "b3"]);
            }
        }
    }
}

#[test]
fn fixture_walk_lists_only_session_files() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("folder")).unwrap();
    for name in ["a.jsonl", "folder/b.jsonl", ".DS_Store", "folder/notes.txt"] {
        fs::write(root.path().join(name), b"\xff\xfe").unwrap();
    }
    let mut found = Vec::new();
    files(root.path(), &mut found);
    found.sort();
    assert_eq!(
        found,
        [
            root.path().join("a.jsonl"),
            root.path().join("folder/b.jsonl")
        ]
    );
}

use rutter::format::{Format, render};
use serde::Serialize;

#[derive(Serialize)]
struct Report {
    label: &'static str,
    missing: Option<u32>,
    items: Vec<u32>,
}

#[test]
fn kinds_serialize_as_their_display_names() {
    for kind in rutter::block::Kind::ALL {
        assert_eq!(serde_json::to_value(kind).unwrap(), kind.to_string());
    }
}

#[test]
fn harnesses_serialize_as_their_display_names() {
    use rutter::harness::Harness;
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        assert_eq!(serde_json::to_value(harness).unwrap(), harness.to_string());
    }
}

fn report() -> Report {
    Report {
        label: "hello",
        missing: None,
        items: vec![],
    }
}

#[test]
fn json_writes_version_first_then_report_fields_with_null_empty_array_and_one_newline() {
    let output = render(Format::Json, 1, &report(), |_| {
        panic!("text called for JSON")
    })
    .unwrap();
    assert_eq!(
        output,
        "{\n  \"schema_version\": 1,\n  \"label\": \"hello\",\n  \"missing\": null,\n  \"items\": []\n}\n"
    );
}

#[test]
fn toon_writes_version_first_then_report_fields_with_null_empty_array_and_one_newline() {
    let output = render(Format::Toon, 2, &report(), |_| {
        panic!("text called for TOON")
    })
    .unwrap();
    assert_eq!(
        output,
        "schema_version: 2\nlabel: hello\nmissing: null\nitems: []\n"
    );
}

#[test]
fn text_calls_the_renderer_once_and_returns_its_bytes_unchanged() {
    let suffix = String::from("\n\n");
    let output = render(Format::Text, 1, &report(), move |report| {
        format!("  {}{suffix}", report.label)
    })
    .unwrap();
    assert_eq!(output, "  hello\n\n");
}

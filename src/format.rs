use clap::ValueEnum;
use serde::Serialize;

use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Text,
    Json,
    Toon,
}

#[derive(Serialize)]
struct Document<'a, T> {
    schema_version: u32,
    #[serde(flatten)]
    report: &'a T,
}

pub fn render<T: Serialize>(
    format: Format,
    schema_version: u32,
    report: &T,
    text: impl FnOnce(&T) -> String,
) -> Result<String, Error> {
    let document = Document {
        schema_version,
        report,
    };
    let output = match format {
        Format::Text => return Ok(text(report)),
        Format::Json => serde_json::to_string_pretty(&document)?,
        Format::Toon => toon_format::encode(&document, &toon_format::EncodeOptions::default())?,
    };
    Ok(output + "\n")
}

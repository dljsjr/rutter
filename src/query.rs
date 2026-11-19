use regex::{Regex, RegexBuilder};

use crate::rank;

#[derive(Clone, Debug)]
pub enum Query {
    Keyword(rank::Terms),
    Regex(Regex),
}

pub fn parse_regex(pattern: &str) -> Result<Query, String> {
    let case_insensitive = true;
    let regex = RegexBuilder::new(pattern)
        .case_insensitive(case_insensitive)
        .build()
        .map_err(|error| error.to_string())?;
    let hir = regex_syntax::ParserBuilder::new()
        .case_insensitive(case_insensitive)
        .build()
        .parse(pattern)
        .map_err(|error| error.to_string())?;
    if hir.properties().minimum_len() == Some(0) {
        return Err("regex must not match empty text".into());
    }
    Ok(Query::Regex(regex))
}

pub(crate) fn first_match(regex: &Regex, text: &str) -> Option<usize> {
    regex
        .find(text)
        .map(|matched| text[..matched.start()].chars().count())
}

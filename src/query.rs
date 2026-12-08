use regex::{Regex, RegexBuilder};

use crate::boolean::BooleanQuery;
use crate::error::UsageError;
use crate::rank;

#[derive(Clone, Debug)]
pub enum Query {
    Keyword(rank::Terms),
    Boolean(BooleanQuery),
    Regex(Regex),
}

#[derive(Clone, Debug)]
pub struct SemanticQuery(String);

impl SemanticQuery {
    pub fn parse(query: &str) -> Result<Self, UsageError> {
        if query.trim().is_empty() {
            return Err(UsageError::BlankSemanticQuery);
        }
        Ok(Self(query.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn parse_regex(pattern: &str) -> Result<Regex, UsageError> {
    let case_insensitive = true;
    let regex = RegexBuilder::new(pattern)
        .case_insensitive(case_insensitive)
        .build()
        .map_err(|source| UsageError::InvalidRegex {
            pattern: pattern.to_owned(),
            source,
        })?;
    let hir = regex_syntax::ParserBuilder::new()
        .case_insensitive(case_insensitive)
        .build()
        .parse(pattern)
        .map_err(|source| UsageError::RegexSyntax {
            pattern: pattern.to_owned(),
            source: Box::new(source),
        })?;
    if hir.properties().minimum_len() == Some(0) {
        return Err(UsageError::RegexMatchesEmpty {
            pattern: pattern.to_owned(),
        });
    }
    Ok(regex)
}

pub(crate) fn first_match(regex: &Regex, text: &str) -> Option<usize> {
    regex
        .find(text)
        .map(|matched| text[..matched.start()].chars().count())
}

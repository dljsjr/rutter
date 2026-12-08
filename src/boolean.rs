use std::borrow::Cow;
use std::iter::Peekable;
use std::vec::IntoIter;

use crate::error::{BooleanError, UsageError};
use crate::normalize::normalize;

const MAX_DEPTH: usize = 32;
const MAX_TOKENS: usize = 256;

#[derive(Clone, Debug)]
pub struct BooleanQuery {
    atoms: Vec<BooleanAtom>,
    expression: Expression,
}

#[derive(Clone, Debug)]
pub struct BooleanAtom {
    text: String,
    positive: bool,
}

impl BooleanQuery {
    pub fn parse(query: &str) -> Result<Self, UsageError> {
        let mut parser = Parser {
            tokens: tokenize(query)?.into_iter().peekable(),
            end: query.len(),
            atoms: Vec::new(),
        };
        let expression = parser.disjunction(Nesting {
            depth: 0,
            positive: true,
        })?;
        if let Some((position, token)) = parser.tokens.next() {
            let reason = if token == Token::Close {
                BooleanError::UnexpectedClose
            } else {
                BooleanError::ExpectedOperator
            };
            return Err(invalid(position, reason));
        }
        Ok(Self {
            atoms: parser.atoms,
            expression,
        })
    }

    pub fn atoms(&self) -> &[BooleanAtom] {
        &self.atoms
    }

    pub fn matches(&self, mut present: impl FnMut(usize) -> bool) -> bool {
        self.expression.matches(&mut present)
    }
}

impl BooleanAtom {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_positive(&self) -> bool {
        self.positive
    }
}

#[derive(Clone, Debug)]
enum Expression {
    Atom(usize),
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
}

impl Expression {
    fn matches(&self, present: &mut impl FnMut(usize) -> bool) -> bool {
        match self {
            Self::Atom(index) => present(*index),
            Self::And(operands) => operands.iter().all(|operand| operand.matches(present)),
            Self::Or(operands) => operands.iter().any(|operand| operand.matches(present)),
            Self::Not(operand) => !operand.matches(present),
        }
    }
}

#[derive(PartialEq)]
enum Token<'a> {
    Literal(Cow<'a, str>),
    And,
    Or,
    Not,
    Open,
    Close,
}

type LocatedToken<'a> = (usize, Token<'a>);

fn tokenize(query: &str) -> Result<Vec<LocatedToken<'_>>, UsageError> {
    let mut tokens = Vec::new();
    let mut rest = query.trim_start();
    while !rest.is_empty() {
        let position = query.len() - rest.len();
        if tokens.len() == MAX_TOKENS {
            return Err(invalid(
                position,
                BooleanError::TooManyTokens { limit: MAX_TOKENS },
            ));
        }
        let (token, next) = if let Some(quoted) = rest.strip_prefix('"') {
            quoted_token(quoted, position)?
        } else {
            bare_token(rest)
        };
        tokens.push((position, token));
        rest = next.trim_start();
    }
    Ok(tokens)
}

fn bare_token(rest: &str) -> (Token<'_>, &str) {
    let end = match rest.as_bytes().first() {
        Some(b'(' | b')') => 1,
        _ => rest
            .find(|ch: char| ch.is_whitespace() || matches!(ch, '(' | ')' | '"'))
            .unwrap_or(rest.len()),
    };
    let (word, next) = rest.split_at(end);
    let token = match word {
        "AND" => Token::And,
        "OR" => Token::Or,
        "NOT" => Token::Not,
        "(" => Token::Open,
        ")" => Token::Close,
        _ => Token::Literal(Cow::Borrowed(word)),
    };
    (token, next)
}

fn quoted_token(quoted: &str, opening: usize) -> Result<(Token<'_>, &str), UsageError> {
    let mut literal = String::new();
    let mut chars = quoted.char_indices();
    while let Some((offset, ch)) = chars.next() {
        match ch {
            '"' if literal.is_empty() => return Err(invalid(opening, BooleanError::EmptyPhrase)),
            '"' => return Ok((Token::Literal(Cow::Owned(literal)), chars.as_str())),
            '\\' => match chars.next() {
                Some((_, escaped @ ('"' | '\\'))) => literal.push(escaped),
                Some((_, found)) => {
                    return Err(invalid(
                        opening + 1 + offset,
                        BooleanError::InvalidEscape { found },
                    ));
                }
                None => {
                    return Err(invalid(
                        opening + 1 + offset,
                        BooleanError::IncompleteEscape,
                    ));
                }
            },
            _ => literal.push(ch),
        }
    }
    Err(invalid(opening, BooleanError::UnclosedPhrase))
}

struct Parser<'a> {
    tokens: Peekable<IntoIter<LocatedToken<'a>>>,
    end: usize,
    atoms: Vec<BooleanAtom>,
}

#[derive(Clone, Copy)]
struct Nesting {
    depth: usize,
    positive: bool,
}

impl Nesting {
    fn descend(self, position: usize, negate: bool) -> Result<Self, UsageError> {
        if self.depth == MAX_DEPTH {
            return Err(invalid(
                position,
                BooleanError::TooDeep { limit: MAX_DEPTH },
            ));
        }
        Ok(Self {
            depth: self.depth + 1,
            positive: self.positive ^ negate,
        })
    }
}

impl Parser<'_> {
    fn disjunction(&mut self, nesting: Nesting) -> Result<Expression, UsageError> {
        self.sequence(
            Token::Or,
            |parser| parser.conjunction(nesting),
            Expression::Or,
        )
    }

    fn conjunction(&mut self, nesting: Nesting) -> Result<Expression, UsageError> {
        self.sequence(
            Token::And,
            |parser| parser.operand(nesting),
            Expression::And,
        )
    }

    fn sequence(
        &mut self,
        operator: Token<'_>,
        operand: impl Fn(&mut Self) -> Result<Expression, UsageError>,
        combine: impl FnOnce(Vec<Expression>) -> Expression,
    ) -> Result<Expression, UsageError> {
        let first = operand(self)?;
        if self
            .tokens
            .next_if(|(_, token)| token == &operator)
            .is_none()
        {
            return Ok(first);
        }
        let mut operands = vec![first, operand(self)?];
        while self
            .tokens
            .next_if(|(_, token)| token == &operator)
            .is_some()
        {
            operands.push(operand(self)?);
        }
        Ok(combine(operands))
    }

    fn group(&mut self, opening: usize, nesting: Nesting) -> Result<Expression, UsageError> {
        let expression = self.disjunction(nesting)?;
        match self.tokens.next() {
            Some((_, Token::Close)) => Ok(expression),
            Some((position, _)) => Err(invalid(position, BooleanError::ExpectedOperator)),
            None => Err(invalid(self.end, BooleanError::MissingClose { opening })),
        }
    }

    fn operand(&mut self, nesting: Nesting) -> Result<Expression, UsageError> {
        match self.tokens.next() {
            Some((_, Token::Literal(literal))) => Ok(self.atom(&literal, nesting.positive)),
            Some((position, Token::Not)) => Ok(Expression::Not(Box::new(
                self.operand(nesting.descend(position, true)?)?,
            ))),
            Some((position, Token::Open)) => {
                self.group(position, nesting.descend(position, false)?)
            }
            next => Err(invalid(
                next.map_or(self.end, |(position, _)| position),
                BooleanError::ExpectedOperand,
            )),
        }
    }

    fn atom(&mut self, literal: &str, positive: bool) -> Expression {
        let text = normalize(literal);
        if let Some((index, atom)) = self
            .atoms
            .iter_mut()
            .enumerate()
            .find(|(_, atom)| atom.text == text)
        {
            atom.positive |= positive;
            return Expression::Atom(index);
        }
        let index = self.atoms.len();
        self.atoms.push(BooleanAtom { text, positive });
        Expression::Atom(index)
    }
}

fn invalid(position: usize, reason: BooleanError) -> UsageError {
    UsageError::InvalidBoolean { position, reason }
}

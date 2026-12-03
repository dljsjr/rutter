use std::fmt;

use crate::error::UsageError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    User,
    Assistant,
    Thinking,
    ToolCall,
    ToolResult,
    CustomMessage,
    Error,
}

impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Kind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::User,
        Self::Assistant,
        Self::Thinking,
        Self::ToolCall,
        Self::ToolResult,
        Self::CustomMessage,
    ];

    pub const OPT_IN: [Self; 1] = [Self::Error];

    /// What `show` prints without `--kinds`: the conversation, and the errors
    /// of the failed requests that stopped the agent.
    pub const SHOWN: [Self; 7] = [
        Self::User,
        Self::Assistant,
        Self::Thinking,
        Self::ToolCall,
        Self::ToolResult,
        Self::CustomMessage,
        Self::Error,
    ];

    pub fn is_opt_in(self) -> bool {
        Self::OPT_IN.contains(&self)
    }
}

impl std::str::FromStr for Kind {
    type Err = UsageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .chain(Self::OPT_IN)
            .find(|kind| kind.to_string() == value)
            .ok_or_else(|| UsageError::UnknownKind {
                name: value.to_owned(),
            })
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::Thinking => "thinking",
            Self::ToolCall => "tool_call",
            Self::ToolResult => "tool_result",
            Self::CustomMessage => "custom_message",
            Self::Error => "error",
        })
    }
}

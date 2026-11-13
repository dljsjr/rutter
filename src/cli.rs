use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Search and read the session history of coding agents")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        value_enum,
        default_value = "text",
        help = "Plain text, or one JSON or TOON document"
    )]
    pub format: crate::format::Format,
    #[arg(
        long,
        global = true,
        value_enum,
        help = "Program that wrote the sessions. Default: the caller's, from AI_AGENT, otherwise pi"
    )]
    pub harness: Option<crate::harness::Harness>,
    #[arg(
        long,
        global = true,
        help = "Root with one folder of sessions for each working directory. Default: the harness's store"
    )]
    pub root: Option<std::path::PathBuf>,
    #[arg(
        long,
        global = true,
        conflicts_with = "root",
        help = "Directory that holds session files directly, such as an identity store"
    )]
    pub session_dir: Option<std::path::PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(
        about = "List the sessions in scope, newest first, with the entry where each one ends"
    )]
    Sessions {
        #[arg(long, default_value_t = 20, value_parser = parse_limit, help = "Most sessions to list")]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    #[command(about = "Print the complete conversation around one entry of a session")]
    Show {
        #[arg(value_parser = parse_id, help = "Complete session id, from a search hit or a session row")]
        session_id: String,
        #[arg(long, value_parser = parse_id, help = "Entry id to center the window on")]
        around: String,
        #[arg(
            long,
            default_value_t = 5,
            help = "Conversation entries to print before the anchor"
        )]
        before: usize,
        #[arg(
            long,
            default_value_t = 5,
            help = "Conversation entries to print after the anchor"
        )]
        after: usize,
    },
    #[command(about = "Rank the blocks that contain every keyword term")]
    Search {
        #[arg(
            long,
            value_parser = parse_keyword,
            help = "Words that must all occur in one block, as case-insensitive substrings"
        )]
        keyword: crate::rank::Terms,
        #[arg(
            long,
            value_delimiter = ',',
            help = "Kinds to search, replacing the default user,assistant: user, assistant, thinking, tool_call, tool_result, custom_message, or all"
        )]
        kinds: Vec<String>,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "KINDS",
            help = "Kinds to remove from the selection, as in --kinds all --exclude thinking"
        )]
        exclude: Vec<String>,
        #[arg(long, default_value_t = 20, value_parser = parse_limit, help = "Most hits to print")]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
}

#[derive(Args)]
pub struct ScopeArgs {
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with = "session",
        help = "Only sessions started in exactly this directory, not its subdirectories"
    )]
    pub project: Option<std::path::PathBuf>,
    #[arg(
        long,
        value_name = "SESSION_ID",
        value_parser = parse_id,
        help = "Only the session with this complete id"
    )]
    pub session: Option<String>,
    #[arg(
        long,
        help = "Also read the session you are running in, which is left out by default"
    )]
    pub include_active: bool,
    #[arg(
        long,
        help = "Also read session files nested under each selected session, such as sub-agent transcripts"
    )]
    pub nested: bool,
    #[arg(
        long,
        value_name = "TIME",
        help = "Entries at or after TIME: a local day, YYYY-MM-DD, or an RFC 3339 timestamp"
    )]
    pub since: Option<String>,
    #[arg(
        long,
        value_name = "TIME",
        help = "Entries before TIME: a local day, YYYY-MM-DD, to its end, or an RFC 3339 timestamp"
    )]
    pub until: Option<String>,
}

pub fn source(
    harness: crate::harness::Harness,
    root: Option<std::path::PathBuf>,
    session_dir: Option<std::path::PathBuf>,
    home: &std::path::Path,
) -> crate::scope::Source {
    use crate::scope::{Location, Source};
    let location = match session_dir {
        Some(session_dir) => Location::SessionDir(session_dir),
        None => Location::Root(root.unwrap_or_else(|| harness.default_root(home))),
    };
    Source { harness, location }
}

fn parse_id(value: &str) -> Result<String, &'static str> {
    if value.trim().is_empty() {
        Err("id must not be empty or whitespace")
    } else {
        Ok(value.to_owned())
    }
}

fn parse_limit(value: &str) -> Result<usize, &'static str> {
    match value.parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err("limit must be at least 1"),
    }
}

fn parse_keyword(value: &str) -> Result<crate::rank::Terms, &'static str> {
    crate::rank::terms(value)
}

pub fn searched_kinds(
    kinds: &[String],
    exclude: &[String],
) -> Result<Vec<crate::block::Kind>, String> {
    use crate::block::Kind;
    let parse = |name: &str, option: &str| -> Result<Kind, String> {
        name.parse().map_err(|_| format!("invalid {option} kind '{name}'; valid names: user, assistant, thinking, tool_call, tool_result, custom_message{}", if option == "--kinds" { ", all" } else { "" }))
    };
    let mut selected = if kinds.is_empty() {
        vec![Kind::User, Kind::Assistant]
    } else {
        Vec::new()
    };
    for name in kinds {
        if name == "all" {
            selected.extend(Kind::ALL);
        } else {
            selected.push(parse(name, "--kinds")?);
        }
    }
    for name in exclude {
        let kind = parse(name, "--exclude")?;
        selected.retain(|selected| *selected != kind);
    }
    if selected.is_empty() {
        return Err("selection must include at least one kind".into());
    }
    Ok(crate::block::Kind::ALL
        .into_iter()
        .filter(|kind| selected.contains(kind))
        .collect())
}

pub fn scope(
    harness: crate::harness::Harness,
    project: Option<&std::path::Path>,
    session: Option<String>,
    include_active: bool,
    nested: bool,
    active: Vec<String>,
    cwd: &std::path::Path,
) -> crate::scope::Scope {
    use crate::scope::{Project, Scope, Target};
    let target = match (project, session) {
        (Some(path), _) => Target::Project(Project::resolve(harness, path, cwd)),
        (_, Some(id)) => Target::Session(id),
        _ => Target::All,
    };
    Scope {
        target,
        nested,
        active_file: None,
        active: active
            .into_iter()
            .filter(|id| !id.is_empty() && !include_active)
            .collect(),
    }
}

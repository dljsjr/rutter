use std::path::Path;

use clap::{ArgGroup, Args, Parser, Subcommand};
use regex::Regex;

use crate::block::Kind;
use crate::boolean::BooleanQuery;
use crate::error::{Error, UsageError};
use crate::harness::{ActiveCaller, Environment, Harness};
use crate::query::{Query, SemanticQuery, parse_regex};
use crate::scope::{Location, Project, Scope, Source, Target};
use crate::session::ContextAnchor;
use crate::skill::Agent;
use crate::tools::ToolPattern;

const DEFAULT_KINDS: [Kind; 2] = [Kind::User, Kind::Assistant];
const MAX_SHOW_ANCHORS: usize = 16;
const MAX_SHOW_BATCH_COUNT: usize = 20;
const EXCLUDE_HELP: &str =
    "Kinds to remove from the selection, as in --kinds all --exclude thinking";

#[derive(Parser)]
#[command(
    version,
    about = "Recall past decisions and work from coding-agent sessions"
)]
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
        help = "Program that wrote the sessions. Default: the caller's, from AI_AGENT or CODEX_THREAD_ID, otherwise pi"
    )]
    pub harness: Option<crate::harness::Harness>,
    #[arg(
        long,
        global = true,
        help = "Root with one folder of sessions for each working directory, or a Codex home with sessions/ and archived_sessions/. Default: the harness's store"
    )]
    pub root: Option<std::path::PathBuf>,
    #[arg(
        long,
        global = true,
        conflicts_with = "root",
        help = "Directory that holds session files directly instead of in one folder for each working directory, such as a folder of Codex rollouts"
    )]
    pub session_dir: Option<std::path::PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    pub fn source(&self, env: &Environment<'_>) -> Result<Source, UsageError> {
        let harness = self.harness.unwrap_or_else(|| Harness::detect(env));
        let location = if let Some(path) = &self.session_dir {
            Location::SessionDir(path.clone())
        } else if let Some(path) = &self.root {
            Location::Root(path.clone())
        } else {
            harness.default_location(env)
        };
        let scope = match &self.command {
            Command::Search { scope, .. }
            | Command::Sessions { scope, .. }
            | Command::Tools { scope, .. } => Some(scope),
            Command::Show { .. } | Command::Skill { .. } => None,
        };
        if let (Location::SessionDir(_), Some(scope)) = (&location, scope) {
            let option = if scope.project.is_some() {
                Some("--project")
            } else if !scope.exclude_project.is_empty() {
                Some("--exclude-project")
            } else {
                None
            };
            if let Some(option) = option {
                return Err(if self.session_dir.is_some() {
                    UsageError::ConflictsWithSessionDir { option }
                } else {
                    UsageError::ConflictsWithSessionDirVariable { option }
                });
            }
        }
        Ok(Source { harness, location })
    }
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
    #[command(about = "Print the complete conversation around one or more entries")]
    Show {
        #[command(flatten)]
        selection: ShowSelection,
        #[arg(
            long,
            default_value_t = 5,
            help = format!("Entries with a selected kind before each anchor. At most {MAX_SHOW_BATCH_COUNT} with --at")
        )]
        before: usize,
        #[arg(
            long,
            default_value_t = 5,
            help = format!("Entries with a selected kind after each anchor. At most {MAX_SHOW_BATCH_COUNT} with --at")
        )]
        after: usize,
        #[arg(
            long,
            value_delimiter = ',',
            help = format!("Kinds to print, replacing the default of every kind: {}", kind_list())
        )]
        kinds: Vec<String>,
        #[arg(long, value_delimiter = ',', value_name = "KINDS", help = EXCLUDE_HELP)]
        exclude: Vec<String>,
    },
    #[command(about = "List tool calls and their outcomes, newest first")]
    Tools {
        #[arg(long, help = "Show inner calls instead of calls to the script tool")]
        inner: bool,
        #[arg(long, help = "Only show calls the harness marked as failed")]
        errors: bool,
        #[arg(
            long,
            value_name = "PATTERN",
            value_parser = ToolPattern::parse,
            help = "Match the whole tool name, ignoring case. * matches any run of characters and ? matches one character"
        )]
        tool: Option<ToolPattern>,
        #[arg(
            long,
            value_name = "REGEX",
            value_parser = parse_regex,
            help = "Match the call text (tool name, space, arguments as JSON), ignoring case unless the pattern uses (?-i)"
        )]
        call: Option<Regex>,
        #[arg(
            long,
            value_name = "REGEX",
            value_parser = parse_regex,
            help = "Match a result block, or an inner call's output or failure text, ignoring case unless the pattern uses (?-i)"
        )]
        result: Option<Regex>,
        #[arg(
            long,
            help = "Print the complete arguments and result instead of snippets"
        )]
        full: bool,
        #[arg(long, default_value_t = 20, value_parser = parse_limit, help = "Most calls to print")]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    #[command(
        about = "Find blocks by keywords, a regular expression, or meaning",
        group(ArgGroup::new("query").required(true).args(["keyword", "keyword_expr", "regex", "semantic"]))
    )]
    Search {
        #[arg(
            long,
            value_name = "WORDS",
            value_parser = parse_keyword,
            help = "Words that must all occur in one block, as case-insensitive substrings"
        )]
        keyword: Option<Query>,
        #[arg(
            long,
            value_name = "EXPR",
            value_parser = parse_boolean_query,
            help = "Match terms and double-quoted phrases in one block with AND, OR, NOT, and parentheses"
        )]
        keyword_expr: Option<Query>,
        #[arg(
            long,
            value_name = "PATTERN",
            value_parser = parse_regex_query,
            help = "Match the original block text, ignoring case unless the pattern uses (?-i)"
        )]
        regex: Option<Query>,
        #[arg(
            long,
            value_name = "QUERY",
            value_parser = SemanticQuery::parse,
            help = "Rank blocks by similarity to a natural-language question or description"
        )]
        semantic: Option<SemanticQuery>,
        #[arg(
            long,
            value_delimiter = ',',
            help = kinds_help()
        )]
        kinds: Vec<String>,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "KINDS",
            help = EXCLUDE_HELP
        )]
        exclude: Vec<String>,
        #[arg(long, default_value_t = 20, value_parser = parse_limit, help = "Most hits to print")]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    #[command(about = "Print the agent skill that matches this binary, or install it")]
    Skill {
        #[arg(
            long,
            value_name = "NAME",
            value_parser = crate::skill::reference,
            help = "Print the reference with this name. Without a name, list the references"
        )]
        reference: Option<Option<crate::skill::Reference>>,
        #[command(subcommand)]
        action: Option<SkillCommand>,
    },
}

#[derive(Args)]
pub struct ShowSelection {
    #[arg(
        required_unless_present = "at",
        value_parser = parse_id,
        help = "Complete session id, from a search hit or a session row"
    )]
    session_id: Option<String>,
    #[arg(
        long,
        required_unless_present = "at",
        value_parser = parse_id,
        help = "Entry id to center the window on"
    )]
    around: Option<String>,
    #[arg(
        long,
        num_args = 2,
        conflicts_with_all = ["session_id", "around"],
        value_names = ["SESSION_ID", "ENTRY_ID"],
        value_parser = parse_id,
        help = format!("Select a window by session id and entry id. Give up to {MAX_SHOW_ANCHORS} pairs")
    )]
    at: Vec<String>,
}

pub enum ShowTarget<'a> {
    Single(ContextAnchor<'a>),
    Batch(Vec<ContextAnchor<'a>>),
}

impl ShowSelection {
    pub fn resolve(&self, before: usize, after: usize) -> Result<ShowTarget<'_>, UsageError> {
        match (
            self.session_id.as_deref(),
            self.around.as_deref(),
            self.at.as_chunks::<2>(),
        ) {
            (Some(session_id), Some(entry_id), ([], [])) => Ok(ShowTarget::Single(ContextAnchor {
                session_id,
                entry_id,
            })),
            (None, None, (pairs @ [_, ..], [])) => {
                if pairs.len() > MAX_SHOW_ANCHORS {
                    return Err(UsageError::TooManyShowAnchors {
                        count: pairs.len(),
                        maximum: MAX_SHOW_ANCHORS,
                    });
                }
                for (option, count) in [("--before", before), ("--after", after)] {
                    if count > MAX_SHOW_BATCH_COUNT {
                        return Err(UsageError::ShowBatchCountTooHigh {
                            option,
                            count,
                            maximum: MAX_SHOW_BATCH_COUNT,
                        });
                    }
                }
                Ok(ShowTarget::Batch(
                    pairs
                        .iter()
                        .map(|[session_id, entry_id]| ContextAnchor {
                            session_id,
                            entry_id,
                        })
                        .collect(),
                ))
            }
            _ => Err(UsageError::InvalidShowSelection),
        }
    }
}

#[derive(Subcommand)]
pub enum SkillCommand {
    #[command(about = "Copy the skill into a folder where agents read skills")]
    Install(InstallArgs),
}

#[derive(Args)]
pub struct InstallArgs {
    #[arg(
        long,
        short = 'g',
        help = "Install into the home directory instead of the project"
    )]
    pub global: bool,
    #[arg(
        long = "agent",
        value_enum,
        value_name = "AGENT",
        help = "Layout to install for. Repeat for more agents. Default: claude-code under Claude Code, otherwise agents"
    )]
    pub agents: Vec<Agent>,
    #[arg(long, value_name = "DIR", help = "Write the skill into <DIR>/rutter")]
    pub dir: Option<std::path::PathBuf>,
    #[arg(
        long,
        short = 'f',
        help = "Replace a rutter folder that holds other files"
    )]
    pub force: bool,
}

#[derive(Args, Default)]
pub struct ScopeArgs {
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with = "session",
        help = "Only sessions of this project. A value with * or ? is a pattern for project folder names, or for Codex working directories"
    )]
    pub project: Option<std::path::PathBuf>,
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with = "session",
        help = "Leave out this project. Repeat to leave out more projects. A value with * or ? is a pattern for project folder names, or for Codex working directories"
    )]
    pub exclude_project: Vec<std::path::PathBuf>,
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
        help = "Also read the nested sessions of each selected session, such as sub-agent transcripts"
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

fn parse_id(value: &str) -> Result<String, UsageError> {
    if value.trim().is_empty() {
        Err(UsageError::EmptyId {
            value: value.to_owned(),
        })
    } else {
        Ok(value.to_owned())
    }
}

fn parse_limit(value: &str) -> Result<usize, UsageError> {
    match value.parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(UsageError::InvalidLimit {
            value: value.to_owned(),
        }),
    }
}

fn parse_keyword(value: &str) -> Result<Query, UsageError> {
    crate::rank::terms(value).map(Query::Keyword)
}

fn parse_boolean_query(value: &str) -> Result<Query, UsageError> {
    BooleanQuery::parse(value).map(Query::Boolean)
}

fn parse_regex_query(value: &str) -> Result<Query, UsageError> {
    parse_regex(value).map(Query::Regex)
}

fn kind_names(kinds: &[Kind], separator: &str) -> String {
    kinds
        .iter()
        .map(Kind::to_string)
        .collect::<Vec<_>>()
        .join(separator)
}

fn kind_list() -> String {
    format!(
        "{}, or all for every kind but {}",
        kind_names(&Kind::SHOWN, ", "),
        kind_names(&Kind::OPT_IN, ", ")
    )
}

fn kinds_help() -> String {
    format!(
        "Kinds to search, replacing the default {}: {}",
        kind_names(&DEFAULT_KINDS, ","),
        kind_list()
    )
}

pub fn searched_kinds(kinds: &[String], exclude: &[String]) -> Result<Vec<Kind>, UsageError> {
    selected_kinds(kinds, exclude, &DEFAULT_KINDS)
}

pub fn shown_kinds(kinds: &[String], exclude: &[String]) -> Result<Vec<Kind>, UsageError> {
    selected_kinds(kinds, exclude, &Kind::SHOWN)
}

fn selected_kinds(
    kinds: &[String],
    exclude: &[String],
    default: &[Kind],
) -> Result<Vec<Kind>, UsageError> {
    let parse = |name: &str, option: &'static str| -> Result<Kind, UsageError> {
        name.parse().map_err(|_| {
            let mut valid: Vec<String> = Kind::SHOWN.iter().map(Kind::to_string).collect();
            if option == "--kinds" {
                valid.push("all".into());
            }
            UsageError::InvalidKind {
                option,
                name: name.to_owned(),
                valid,
            }
        })
    };
    let mut selected = if kinds.is_empty() {
        default.to_vec()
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
        return Err(UsageError::NoKindSelected);
    }
    Ok(Kind::ALL
        .into_iter()
        .chain(Kind::OPT_IN)
        .filter(|kind| selected.contains(kind))
        .collect())
}

impl InstallArgs {
    pub fn destinations(
        &self,
        cwd: &Path,
        env: &Environment<'_>,
    ) -> Result<Vec<std::path::PathBuf>, Error> {
        if let Some(dir) = &self.dir {
            return Ok(vec![dir.join(crate::skill::FOLDER)]);
        }
        let home = env("HOME").filter(|home| !home.is_empty());
        let base = if self.global {
            Path::new(home.as_deref().ok_or(Error::HomeNotSet)?)
        } else {
            crate::skill::project_root(cwd)
        };
        let agents = if self.agents.is_empty() {
            vec![Agent::caller(env)]
        } else {
            self.agents.clone()
        };
        let mut destinations = Vec::new();
        for agent in agents {
            let destination = base.join(agent.skills_folder()).join(crate::skill::FOLDER);
            if !destinations.contains(&destination) {
                destinations.push(destination);
            }
        }
        Ok(destinations)
    }
}

impl ScopeArgs {
    pub fn resolve(
        self,
        harness: Harness,
        cwd: &Path,
        env: &Environment<'_>,
    ) -> Result<Scope, Error> {
        let caller = if self.include_active || self.session.is_some() {
            ActiveCaller::default()
        } else {
            harness.active_caller(env)
        };
        let home = env("HOME");
        let home = home.as_deref().map(Path::new);
        let resolve = |path: &Path, option| {
            Project::resolve(harness, path, cwd, home).map_err(|source| {
                Error::InvalidProjectPattern {
                    option,
                    pattern: path.to_path_buf(),
                    source,
                }
            })
        };
        let target = match (self.project, self.session) {
            (Some(path), _) => Target::Project(resolve(&path, "--project")?),
            (_, Some(id)) => Target::Session(id),
            _ => Target::All,
        };
        let exclude_projects = self
            .exclude_project
            .iter()
            .map(|path| resolve(path, "--exclude-project"))
            .collect::<Result<_, _>>()?;
        Ok(Scope {
            target,
            exclude_projects,
            nested: self.nested,
            active: caller.ids,
            active_file: caller.file,
        })
    }
}

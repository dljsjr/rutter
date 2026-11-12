use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
pub struct Cli {
    #[arg(long, global = true, value_enum, default_value = "text")]
    pub format: crate::format::Format,
    #[arg(long, global = true, value_enum)]
    pub harness: Option<crate::harness::Harness>,
    #[arg(long, global = true)]
    pub root: Option<std::path::PathBuf>,
    #[arg(long, global = true, conflicts_with = "root")]
    pub session_dir: Option<std::path::PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Sessions {
        #[arg(long, default_value_t = 20, value_parser = parse_limit)]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    Show {
        #[arg(value_parser = parse_id)]
        session_id: String,
        #[arg(long, value_parser = parse_id)]
        around: String,
        #[arg(long, default_value_t = 5)]
        before: usize,
        #[arg(long, default_value_t = 5)]
        after: usize,
    },
    Search {
        #[arg(long, value_parser = parse_keyword)]
        keyword: crate::rank::Terms,
        #[arg(long, value_delimiter = ',')]
        include: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        exclude: Vec<String>,
        #[arg(long, default_value_t = 20, value_parser = parse_limit)]
        limit: usize,
        #[command(flatten)]
        scope: ScopeArgs,
    },
}

#[derive(Args)]
pub struct ScopeArgs {
    #[arg(long, value_name = "PATH", conflicts_with = "session")]
    pub project: Option<std::path::PathBuf>,
    #[arg(long, value_name = "SESSION_ID", value_parser = parse_id)]
    pub session: Option<String>,
    #[arg(long)]
    pub include_active: bool,
    #[arg(long, value_name = "TIME")]
    pub since: Option<String>,
    #[arg(long, value_name = "TIME")]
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
    include: &[String],
    exclude: &[String],
) -> Result<Vec<crate::block::Kind>, String> {
    use crate::block::Kind;
    let parse = |name: &str, option: &str| -> Result<Kind, String> {
        name.parse().map_err(|_| format!("invalid {option} kind '{name}'; valid names: user, assistant, thinking, tool_call, tool_result, custom_message{}", if option == "--include" { ", all" } else { "" }))
    };
    let mut selected = if include.is_empty() {
        vec![Kind::User, Kind::Assistant]
    } else {
        Vec::new()
    };
    for name in include {
        if name == "all" {
            selected.extend(Kind::ALL);
        } else {
            selected.push(parse(name, "--include")?);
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
        active: active
            .into_iter()
            .filter(|id| !id.is_empty() && !include_active)
            .collect(),
    }
}

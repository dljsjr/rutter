use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command, ScopeArgs};
use rutter::scope::{Location, Scope};
use rutter::time::TimeRange;

enum Error {
    Usage(String),
    Runtime(anyhow::Error),
}

impl From<anyhow::Error> for Error {
    fn from(error: anyhow::Error) -> Self {
        Self::Runtime(error)
    }
}

fn scope_options(
    harness: rutter::harness::Harness,
    args: ScopeArgs,
) -> Result<(Scope, TimeRange), Error> {
    let zone = jiff::tz::TimeZone::system();
    let since = args
        .since
        .as_deref()
        .map(|value| rutter::time::since(value, &zone))
        .transpose()
        .map_err(Error::Usage)?;
    let until = args
        .until
        .as_deref()
        .map(|value| rutter::time::until(value, &zone))
        .transpose()
        .map_err(Error::Usage)?;
    let cwd = std::env::current_dir().map_err(anyhow::Error::from)?;
    let mut active: Vec<String> = std::env::var(harness.active_variable())
        .ok()
        .into_iter()
        .collect();
    if harness == rutter::harness::Harness::ClaudeCode
        && !args.include_active
        && args.session.is_none()
        && let Some(path) =
            std::env::var_os("SANDPIPER_SESSION_FILE").filter(|path| !path.is_empty())
    {
        let path = std::path::PathBuf::from(path);
        active.extend(
            rutter::harness::pi::linked_claude_code_sessions(&path).map_err(|error| {
                anyhow::anyhow!(
                    "cannot read the active session file {}: {error}",
                    path.display()
                )
            })?,
        );
    }
    let scope = rutter::cli::scope(
        harness,
        args.project.as_deref(),
        args.session,
        args.include_active,
        args.nested,
        active,
        &cwd,
    );
    Ok((scope, TimeRange { since, until }))
}

fn run(cli: Cli) -> Result<String, Error> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let ai_agent = std::env::var("AI_AGENT").ok();
    let harness = cli
        .harness
        .unwrap_or_else(|| rutter::harness::Harness::detect(ai_agent.as_deref()));
    let source = rutter::cli::source(harness, cli.root, cli.session_dir, &home);
    if matches!(&cli.command, Command::Search { scope, .. } | Command::Sessions { scope, .. } if scope.project.is_some())
        && matches!(source.location, Location::SessionDir(_))
    {
        return Err(Error::Usage(
            "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'"
                .into(),
        ));
    }
    Ok(match cli.command {
        Command::Sessions { limit, scope } => {
            let (scope, range) = scope_options(harness, scope)?;
            rutter::sessions::sessions(&source, &scope, &range, limit, cli.format)?
        }
        Command::Search {
            keyword,
            limit,
            kinds,
            exclude,
            scope,
        } => {
            let searched = rutter::cli::searched_kinds(&kinds, &exclude).map_err(Error::Usage)?;
            let (scope, range) = scope_options(harness, scope)?;
            rutter::search::search(
                &source, &keyword, &searched, limit, &scope, &range, cli.format,
            )?
        }
        Command::Show {
            session_id,
            around,
            before,
            after,
        } => rutter::show::show(&source, &session_id, &around, before, after, cli.format)?,
    })
}

fn main() -> ExitCode {
    let result = run(Cli::parse()).and_then(|output| {
        std::io::stdout()
            .write_all(output.as_bytes())
            .map_err(anyhow::Error::from)
            .map_err(Error::Runtime)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let (code, message) = match error {
                Error::Usage(message) => (ExitCode::from(2), message),
                Error::Runtime(error) => (ExitCode::FAILURE, error.to_string()),
            };
            let _ = writeln!(std::io::stderr(), "{message}");
            code
        }
    }
}

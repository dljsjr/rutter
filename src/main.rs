use std::fmt;
use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command, ScopeArgs, SkillCommand};
use rutter::error::UsageError;
use rutter::harness::{Environment, Harness};
use rutter::scope::Scope;
use rutter::time::TimeRange;

/// Why a run failed. The type of the error decides the exit status: errors of
/// the command line exit with 2, all others with 1.
enum Failure {
    Usage(UsageError),
    Runtime(anyhow::Error),
}

impl From<UsageError> for Failure {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}

impl From<rutter::error::Error> for Failure {
    fn from(error: rutter::error::Error) -> Self {
        Self::Runtime(error.into())
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Self::Runtime(error.into())
    }
}

impl Failure {
    fn exit_code(&self) -> ExitCode {
        match self {
            Self::Usage(_) => ExitCode::from(2),
            Self::Runtime(_) => ExitCode::FAILURE,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(error) => write!(formatter, "{error}"),
            Self::Runtime(error) => write!(formatter, "{error}"),
        }
    }
}

fn scope_options(
    harness: Harness,
    args: ScopeArgs,
    env: &Environment<'_>,
) -> Result<(Scope, TimeRange), Failure> {
    let zone = jiff::tz::TimeZone::system();
    let since = args
        .since
        .as_deref()
        .map(|value| rutter::time::since(value, &zone))
        .transpose()?;
    let until = args
        .until
        .as_deref()
        .map(|value| rutter::time::until(value, &zone))
        .transpose()?;
    let cwd = std::env::current_dir()?;
    Ok((
        args.resolve(harness, &cwd, env)?,
        TimeRange { since, until },
    ))
}

fn run(cli: Cli) -> Result<String, Failure> {
    let env = |key: &str| std::env::var_os(key);
    let source = cli.source(&env)?;
    let harness = source.harness;
    Ok(match cli.command {
        Command::Sessions { limit, scope } => {
            let (scope, range) = scope_options(harness, scope, &env)?;
            rutter::sessions::sessions(&source, &scope, &range, limit, cli.format)?
        }
        Command::Tools {
            inner,
            errors,
            tool,
            call,
            result,
            full,
            limit,
            scope,
        } => {
            let (scope, range) = scope_options(harness, scope, &env)?;
            let filters = rutter::tools::Filters {
                errors,
                tool: tool.as_ref(),
                call: call.as_ref(),
                result: result.as_ref(),
            };
            let tools = if inner {
                rutter::tools::inner_tools
            } else {
                rutter::tools::tools
            };
            tools(&source, &scope, &range, filters, limit, full, cli.format)?
        }
        Command::Search {
            keyword,
            regex,
            limit,
            kinds,
            exclude,
            scope,
        } => {
            let query = keyword.or(regex).ok_or(UsageError::MissingQuery)?;
            let searched = rutter::cli::searched_kinds(&kinds, &exclude)?;
            let (scope, range) = scope_options(harness, scope, &env)?;
            rutter::search::search(
                &source, &query, &searched, limit, &scope, &range, cli.format,
            )?
        }
        Command::Show {
            session_id,
            around,
            before,
            after,
            kinds,
            exclude,
        } => {
            let shown = rutter::cli::shown_kinds(&kinds, &exclude)?;
            rutter::show::show(
                &source,
                &session_id,
                &around,
                before,
                after,
                &shown,
                cli.format,
            )?
        }
        Command::Skill { reference, action } => match (action, reference) {
            (Some(SkillCommand::Install(_)), Some(_)) => {
                return Err(UsageError::InstallWithReference.into());
            }
            (Some(SkillCommand::Install(args)), None) => {
                let cwd = std::env::current_dir()?;
                let installations =
                    rutter::skill::install(&args.destinations(&cwd, &env)?, args.force)?;
                rutter::skill::render_document(cli.format, &installations)?
            }
            (None, None) => rutter::skill::SKILL.to_owned(),
            (None, Some(None)) => rutter::skill::reference_names(),
            (None, Some(Some(reference))) => reference.text.to_owned(),
        },
    })
}

fn main() -> ExitCode {
    let result =
        run(Cli::parse()).and_then(
            |output| match std::io::stdout().write_all(output.as_bytes()) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
                Err(error) => Err(error.into()),
            },
        );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            let _ = writeln!(std::io::stderr(), "{failure}");
            failure.exit_code()
        }
    }
}

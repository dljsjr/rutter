use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command, ScopeArgs, SkillCommand};
use rutter::harness::{Environment, Harness};
use rutter::scope::Scope;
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
    harness: Harness,
    args: ScopeArgs,
    env: &Environment<'_>,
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
    Ok((
        args.resolve(harness, &cwd, env)?,
        TimeRange { since, until },
    ))
}

fn run(cli: Cli) -> Result<String, Error> {
    let env = |key: &str| std::env::var_os(key);
    let source = cli
        .source(&env)
        .map_err(|message| Error::Usage(message.into()))?;
    let harness = source.harness;
    Ok(match cli.command {
        Command::Sessions { limit, scope } => {
            let (scope, range) = scope_options(harness, scope, &env)?;
            rutter::sessions::sessions(&source, &scope, &range, limit, cli.format)?
        }
        Command::Tools {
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
            rutter::tools::tools(&source, &scope, &range, filters, limit, full, cli.format)?
        }
        Command::Search {
            keyword,
            regex,
            limit,
            kinds,
            exclude,
            scope,
        } => {
            let query = keyword
                .or(regex)
                .ok_or_else(|| Error::Usage("search requires --keyword or --regex".into()))?;
            let searched = rutter::cli::searched_kinds(&kinds, &exclude).map_err(Error::Usage)?;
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
            let shown = rutter::cli::shown_kinds(&kinds, &exclude).map_err(Error::Usage)?;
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
                return Err(Error::Usage(
                    "the subcommand 'install' cannot be used with '--reference'".into(),
                ));
            }
            (Some(SkillCommand::Install(args)), None) => {
                let cwd = std::env::current_dir().map_err(anyhow::Error::from)?;
                rutter::skill::render(&rutter::skill::install(
                    &args.destinations(&cwd, &env)?,
                    args.force,
                )?)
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
                Err(error) => Err(Error::Runtime(error.into())),
            },
        );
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

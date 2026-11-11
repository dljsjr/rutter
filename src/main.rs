use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command, ScopeArgs};
use rutter::scope::{Scope, Source};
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

fn scope_options(args: ScopeArgs) -> Result<(Scope, TimeRange), Error> {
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
    let scope = rutter::cli::scope(
        args.project.as_deref(),
        args.session,
        args.include_active,
        std::env::var("SANDPIPER_SESSION_ID").ok(),
        &cwd,
    );
    Ok((scope, TimeRange { since, until }))
}

fn run(cli: Cli) -> Result<String, Error> {
    let source = rutter::cli::source(cli.root, cli.session_dir);
    if matches!(&cli.command, Command::Search { scope, .. } | Command::Sessions { scope, .. } if scope.project.is_some())
        && matches!(source, Source::SessionDir(_))
    {
        return Err(Error::Usage(
            "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'"
                .into(),
        ));
    }
    Ok(match cli.command {
        Command::Sessions { limit, scope } => {
            let (scope, range) = scope_options(scope)?;
            rutter::sessions::sessions(&source, &scope, &range, limit)?
        }
        Command::Search {
            keyword,
            limit,
            include,
            exclude,
            scope,
        } => {
            let searched = rutter::cli::searched_kinds(&include, &exclude).map_err(Error::Usage)?;
            let (scope, range) = scope_options(scope)?;
            rutter::search::search(&source, &keyword, &searched, limit, &scope, &range)?
        }
        Command::Show {
            session_id,
            around,
            before,
            after,
        } => rutter::show::show(&source, &session_id, &around, before, after)?,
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

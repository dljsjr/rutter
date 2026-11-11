use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command};

fn main() -> ExitCode {
    let cli = Cli::parse();
    if matches!(
        &cli.command,
        Command::Search {
            project: Some(_),
            ..
        }
    ) && cli.session_dir.is_some()
    {
        let _ = writeln!(
            std::io::stderr(),
            "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'"
        );
        return ExitCode::from(2);
    }
    let source = rutter::cli::source(cli.root, cli.session_dir);
    let result = match cli.command {
        Command::Search {
            keyword,
            limit,
            include,
            exclude,
            project,
            session,
            include_active,
            since,
            until,
        } => {
            let searched = match rutter::cli::searched_kinds(&include, &exclude) {
                Ok(searched) => searched,
                Err(error) => {
                    let _ = writeln!(std::io::stderr(), "{error}");
                    return ExitCode::from(2);
                }
            };
            let zone = jiff::tz::TimeZone::system();
            let since = match since
                .as_deref()
                .map(|value| rutter::time::since(value, &zone))
                .transpose()
            {
                Ok(bound) => bound,
                Err(error) => {
                    let _ = writeln!(std::io::stderr(), "{error}");
                    return ExitCode::from(2);
                }
            };
            let until = match until
                .as_deref()
                .map(|value| rutter::time::until(value, &zone))
                .transpose()
            {
                Ok(bound) => bound,
                Err(error) => {
                    let _ = writeln!(std::io::stderr(), "{error}");
                    return ExitCode::from(2);
                }
            };
            let range = rutter::time::TimeRange { since, until };
            std::env::current_dir()
                .map_err(anyhow::Error::from)
                .and_then(|cwd| {
                    let scope = rutter::cli::scope(
                        project.as_deref(),
                        session,
                        include_active,
                        std::env::var("SANDPIPER_SESSION_ID").ok(),
                        &cwd,
                    );
                    rutter::search::search(&source, &keyword, &searched, limit, &scope, &range)
                })
        }
        Command::Show {
            session_id,
            around,
            before,
            after,
        } => rutter::show::show(&source, &session_id, &around, before, after),
    }
    .and_then(|output| {
        std::io::stdout()
            .write_all(output.as_bytes())
            .map_err(Into::into)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}

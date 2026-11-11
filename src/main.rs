use std::io::Write;
use std::process::ExitCode;

use clap::Parser;
use rutter::cli::{Cli, Command};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Command::Search {
        keyword,
        limit,
        include,
        exclude,
    } = cli.command;
    let searched = match rutter::cli::searched_kinds(&include, &exclude) {
        Ok(searched) => searched,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            return ExitCode::from(2);
        }
    };
    let result = rutter::search::search(&cli.dir, &keyword, &searched, limit).and_then(|output| {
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

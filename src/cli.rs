use clap::{Parser, Subcommand};

#[derive(Parser)]
pub struct Cli {
    #[arg(long, global = true, default_value_os_t = default_dir())]
    pub dir: std::path::PathBuf,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Search {
        #[arg(long, value_parser = parse_keyword)]
        keyword: String,
        #[arg(long, default_value_t = 20, value_parser = parse_limit)]
        limit: usize,
    },
}

fn default_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(".sandpiper/agent/sessions")
}

fn parse_limit(value: &str) -> Result<usize, &'static str> {
    match value.parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err("limit must be at least 1"),
    }
}

fn parse_keyword(value: &str) -> Result<String, &'static str> {
    if crate::rank::terms(value).is_empty() {
        Err("keyword must contain a term")
    } else {
        Ok(value.to_owned())
    }
}

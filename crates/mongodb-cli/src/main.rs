use std::io::{self, Write};

use clap::error::ErrorKind;
use mongodb_cli::args::{Command, OutputFormat, SkillsCommand};
use mongodb_cli::dispatch::{self, AppError};
use mongodb_cli::gate;
use mongodb_cli::output::{emit_error, emit_success, exit_code, json_mode};
use mongodb_client::ErrorCode;

#[tokio::main]
async fn main() {
    let first = std::env::args_os().nth(1);
    if matches!(
        first.as_deref().and_then(std::ffi::OsStr::to_str),
        Some("__complete-language" | "__complete-profiles")
    ) {
        #[derive(clap::Parser)]
        struct CompletionOptions {
            #[arg(long)]
            config_file: Option<std::path::PathBuf>,
        }
        let options = <CompletionOptions as clap::Parser>::parse_from(std::env::args_os().skip(1));
        let path = options.config_file.as_deref();
        if first.as_deref() == Some(std::ffi::OsStr::new("__complete-language")) {
            let lang = mongodb_cli::completion::language_from(path);
            println!(
                "{}",
                if lang == mongodb_cli::args::Language::Zh {
                    "zh"
                } else {
                    "en"
                }
            );
        } else {
            let mut out = io::stdout().lock();
            for name in mongodb_cli::completion::profiles_from(path) {
                if writeln!(out, "{name}").is_err() {
                    break;
                }
            }
        }
        return;
    }
    if std::env::args_os().len() == 1 {
        let mut cmd = gate::command(None);
        let _ = cmd.print_long_help();
        println!();
        return;
    }
    if std::env::args_os().skip(1).eq(["-v"]) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let config_hint = gate::config_file_hint();
    let mut cli = match gate::try_parse(config_hint.as_deref()).and_then(|cli| {
        mongodb_cli::args::validate_global_flags()?;
        Ok(cli)
    }) {
        Ok(cli) => cli,
        Err(error) if error.kind() == ErrorKind::DisplayVersion => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            let _ = error.print();
            return;
        }
        Err(error) => {
            let arguments: Vec<_> = std::env::args().collect();
            let format = requested_output_format(&arguments);
            let raw = arguments.iter().any(|argument| argument == "--raw");
            let hint = json_argument_hint(&error);
            let failure = match gate::disabled_group_error(&error, config_hint.as_deref()) {
                Some(failure) => failure,
                // Clap's rendering keeps multi-line usage errors and the help shown for a
                // missing subcommand readable; the single-line text writer would escape them.
                None if !json_mode(format, raw) => {
                    let _ = error.print();
                    if let Some(hint) = hint {
                        let _ = writeln!(io::stderr().lock(), "hint: {hint}");
                    }
                    std::process::exit(exit_code(ErrorCode::Validation));
                }
                None => AppError::validation(concise_message(&error)).with_hint(
                    hint.unwrap_or("Run `mongodb-cli --help` or the subcommand's `--help`"),
                ),
            };
            emit_error(format, raw, &failure);
            std::process::exit(exit_code(failure.code));
        }
    };
    if cli.json || cli.output == OutputFormat::Raw {
        cli.raw |= cli.output == OutputFormat::Raw;
        cli.output = OutputFormat::Json;
    }
    match dispatch::run(&cli).await {
        Ok(result) => {
            let failure_code = result.failure_code;
            // A completed check still emits the normal report, including to --out-file.
            let drift = matches!(
                cli.command,
                Command::Skills {
                    command: SkillsCommand::Status { check: true, .. }
                }
            ) && result
                .data
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["status"] != "current"));
            if cli.verbose {
                let _ = writeln!(
                    io::stderr().lock(),
                    "mongodb-cli: command={} elapsedMs={}",
                    result.command,
                    result.meta.elapsed_ms.unwrap_or_default()
                );
            }
            // Streaming commands such as `documents export --out -` already wrote stdout.
            if !result.emitted
                && let Err(error) = (if let Some(path) = &cli.out_file
                    && failure_code.is_none()
                {
                    mongodb_cli::output::emit_file(
                        path,
                        cli.output,
                        cli.raw,
                        &result.command,
                        result.data,
                        result.meta,
                    )
                } else {
                    emit_success(
                        cli.output,
                        cli.raw,
                        &result.command,
                        result.data,
                        result.meta,
                    )
                })
                && error.kind() != io::ErrorKind::BrokenPipe
            {
                emit_error(
                    cli.output,
                    cli.raw,
                    &AppError::new(
                        ErrorCode::IncompatibleResponse,
                        format!("failed to write output: {error}"),
                    ),
                );
                std::process::exit(7);
            }
            if let Some(code) = failure_code {
                std::process::exit(exit_code(code));
            }
            if drift {
                std::process::exit(1);
            }
        }
        Err(error) => {
            emit_error(cli.output, cli.raw, &error);
            std::process::exit(exit_code(error.code));
        }
    }
}

/// A stray positional argument that looks like JSON was meant for a flag such as `--pipeline`.
fn json_argument_hint(error: &clap::Error) -> Option<&'static str> {
    use clap::error::{ContextKind, ContextValue};
    if error.kind() != ErrorKind::UnknownArgument {
        return None;
    }
    let Some(ContextValue::String(argument)) = error.get(ContextKind::InvalidArg) else {
        return None;
    };
    match argument.trim_start().chars().next() {
        Some('[') => Some("pass a pipeline with --pipeline '<json>' or --file <path>"),
        Some('{') => Some("pass JSON with its flag, such as --filter, --documents, or --update"),
        _ => None,
    }
}

/// Clap's first line and its tips, without the usage block that `--help` shows anyway.
fn concise_message(error: &clap::Error) -> String {
    if error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
        return "a subcommand is required".to_owned();
    }
    let text = error.to_string();
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default();
    let first = first.strip_prefix("error: ").unwrap_or(first);
    let tips: Vec<&str> = lines
        .map(str::trim)
        .filter(|line| line.starts_with("tip:"))
        .collect();
    if tips.is_empty() {
        first.to_owned()
    } else {
        format!("{first}; {}", tips.join("; "))
    }
}

fn requested_output_format(arguments: &[String]) -> OutputFormat {
    if arguments.iter().any(|arg| arg == "--json") {
        return OutputFormat::Json;
    }
    for (index, argument) in arguments.iter().enumerate() {
        let value = argument.strip_prefix("--output=").or_else(|| {
            (argument == "--output")
                .then(|| arguments.get(index + 1))
                .flatten()
                .map(String::as_str)
        });
        match value {
            Some("json" | "raw") => return OutputFormat::Json,
            Some("table" | "text") => return OutputFormat::Table,
            Some("auto") => return OutputFormat::Auto,
            _ => {}
        }
    }
    OutputFormat::Auto
}

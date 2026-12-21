//! `box-adb record` and `box-adb replay` subcommands.

use std::fs;
use std::path::PathBuf;

use crate::help::{RECORD_HELP, REPLAY_HELP};

pub(crate) fn record_command(args: &[String]) -> Result<(), String> {
    use box_cli::record;
    let sub = args.first().map(String::as_str).unwrap_or("status");
    match sub {
        "start" => {
            let mut file: Option<PathBuf> = None;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--file" | "-f" => {
                        file = Some(PathBuf::from(args.get(index + 1).ok_or("--file needs a path")?));
                        index += 2;
                    }
                    other => {
                        file = Some(PathBuf::from(other));
                        index += 1;
                    }
                }
            }
            println!("{}", record::start(file.as_deref())?);
        }
        "stop" => println!("{}", record::stop()?),
        "status" => println!("{}", record::status()?),
        "clear" => {
            let file = args.get(1).map(PathBuf::from);
            println!("{}", record::clear(file.as_deref())?);
        }
        "show" => {
            let mut file: Option<PathBuf> = None;
            let mut last: Option<usize> = None;
            let mut raw = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--raw" => {
                        raw = true;
                        index += 1;
                    }
                    "--last" | "-n" => {
                        last = Some(
                            args.get(index + 1)
                                .ok_or("--last needs a count")?
                                .parse()
                                .map_err(|_| "invalid --last count")?,
                        );
                        index += 2;
                    }
                    other => {
                        file = Some(PathBuf::from(other));
                        index += 1;
                    }
                }
            }
            let path = file
                .or_else(record::record_path)
                .ok_or("no recording file: pass a path or run `box-adb record start`")?;
            if raw {
                print!("{}", fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?);
                return Ok(());
            }
            let steps = record::load_steps(&path)?;
            let skip = last.map(|n| steps.len().saturating_sub(n)).unwrap_or(0);
            for (index, step) in steps.iter().enumerate().skip(skip) {
                let status = match step.ok {
                    Some(true) => "ok",
                    Some(false) => "err",
                    None => "?",
                };
                let target = step
                    .target
                    .as_ref()
                    .map(|target| format!(" target={}", target.label()))
                    .unwrap_or_default();
                println!(
                    "#{}\t{status}\t{:.1} ms\t{}{}{}",
                    index + 1,
                    step.ms,
                    step.argv.join(" "),
                    target,
                    step.guards_label()
                );
            }
        }
        "--help" | "-h" | "help" => println!("{RECORD_HELP}"),
        other => return Err(format!("unknown record command {other:?}\n{RECORD_HELP}")),
    }
    Ok(())
}

pub(crate) fn replay_command(args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{REPLAY_HELP}");
        return Ok(());
    }
    let (path, options) = box_cli::record::parse_replay_options(args)?;
    let path = path
        .or_else(box_cli::record::record_path)
        .ok_or("no recording file: pass a path or run `box-adb record start`")?;
    let summary = box_cli::replay_actions(&path, &options)?;
    if options.json {
        println!("{}", summary.to_json());
    } else if !options.quiet {
        println!("{}", summary.human());
    }
    if summary.failed > 0 {
        return Err(format!("{} step(s) failed", summary.failed));
    }
    Ok(())
}

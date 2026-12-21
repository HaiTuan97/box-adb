//! Replay options and their command-line parser.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct ReplayOptions {
    /// Re-resolve recorded pointer targets by UI identity (default).
    pub semantic: bool,
    pub dry_run: bool,
    /// Continue after a failing step instead of stopping.
    pub keep_going: bool,
    /// 1-based first step.
    pub from: usize,
    /// 1-based last step, inclusive.
    pub to: Option<usize>,
    pub delay_ms: u64,
    pub quiet: bool,
    pub json: bool,
}

impl Default for ReplayOptions {
    fn default() -> Self {
        Self {
            semantic: true,
            dry_run: false,
            keep_going: false,
            from: 1,
            to: None,
            delay_ms: 0,
            quiet: false,
            json: false,
        }
    }
}

pub fn parse_replay_options(args: &[String]) -> Result<(Option<PathBuf>, ReplayOptions), String> {
    let mut path = None;
    let mut options = ReplayOptions::default();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--semantic" => {
                options.semantic = true;
                index += 1;
            }
            "--exact" => {
                options.semantic = false;
                index += 1;
            }
            "--dry-run" => {
                options.dry_run = true;
                index += 1;
            }
            "--keep-going" => {
                options.keep_going = true;
                index += 1;
            }
            "--quiet" | "-q" => {
                options.quiet = true;
                index += 1;
            }
            "--json" => {
                options.json = true;
                index += 1;
            }
            "--from" => {
                options.from = parse_number(args.get(index + 1), "--from")?;
                index += 2;
            }
            "--to" => {
                options.to = Some(parse_number(args.get(index + 1), "--to")?);
                index += 2;
            }
            "--delay" => {
                options.delay_ms = parse_number(args.get(index + 1), "--delay")?;
                index += 2;
            }
            "--help" | "-h" => {
                return Err(
                    "Usage: box-adb replay [file] [--exact|--semantic] [--dry-run] [--keep-going] [--from N] [--to N] [--delay MS] [--quiet] [--json]"
                        .to_owned(),
                );
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown replay option {other}"));
            }
            other => {
                if path.is_some() {
                    return Err(format!("unexpected replay argument {other}"));
                }
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    if options.from == 0 {
        return Err("--from is 1-based".to_owned());
    }
    if let Some(to) = options.to
        && to < options.from
    {
        return Err(format!("--to ({to}) is before --from ({})", options.from));
    }
    Ok((path, options))
}

fn parse_number<T>(value: Option<&String>, flag: &str) -> Result<T, String>
where
    T: std::str::FromStr,
{
    value
        .ok_or_else(|| format!("{flag} needs a value"))?
        .parse()
        .map_err(|_| format!("invalid value for {flag}"))
}

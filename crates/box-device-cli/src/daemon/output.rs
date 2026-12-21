//! Command output type and daemon response writer.

use std::io::{self, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

use crate::daemon::info::escape_field;

pub(crate) fn resolve_path(cwd: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

pub(crate) struct CmdOutput {
    stdout: String,
    stderr: String,
    code: i32,
}

impl CmdOutput {
    pub(crate) fn ok(stdout: String) -> Self {
        Self {
            stdout,
            stderr: String::new(),
            code: 0,
        }
    }

    pub(crate) fn err(stderr: String) -> Self {
        Self {
            stdout: String::new(),
            stderr,
            code: 1,
        }
    }
}

pub(crate) fn write_response(stream: &mut TcpStream, resp: &CmdOutput) -> io::Result<()> {
    for line in resp.stdout.lines() {
        writeln!(stream, "O:{}", escape_field(line))?;
    }
    for line in resp.stderr.lines() {
        writeln!(stream, "E:{}", escape_field(line))?;
    }
    writeln!(stream, "X:{}", resp.code)?;
    stream.flush()
}

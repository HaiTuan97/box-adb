//! Library entry points.

use crate::args::parse_args_from;
use crate::gui::run_gui;


pub fn run_with_prog(prog: &str, args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h")
        || args.first().map(String::as_str) == Some("help")
    {
        println!(
            "Usage: {prog} [-s|--serial SERIAL_OR_ALIAS] [-d|--select-usb] [-e|--select-tcpip] [-S|--turn-screen-off|--screen-off] [-w|--stay-awake] [-t|--show-touches] [--always-on-top] [--window-title TITLE] [--no-audio|--no-audio-playback] [-m|--max-size SIZE] [--max-fps FPS] [-r|--record PATH] [--keymap PATH] [SERIAL_OR_ALIAS]"
        );
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-v" || arg == "-V")
        || args.first().map(String::as_str) == Some("version")
    {
        println!("{prog} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    run_gui(parse_args_from(args)?)
}

pub fn run(args: &[String]) -> Result<(), String> {
    run_with_prog("box-adb mirror", args)
}

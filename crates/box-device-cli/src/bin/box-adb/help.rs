//! Help text for the box-adb entry point.

pub(crate) fn box_help() {
    println!(
        "box-adb {} — Rust ADB client, device CLI, daemon, MCP server, and screen mirror\n\n\
         Box subcommands:\n  \
           box-adb device <cmd>     Device CLI (status, apps, push/pull, screenshot, screen, tap/swipe, logcat, UI, aliases)\n  \
           box-adb device <cmd> -h  Show per-subcommand usage\n  \
           box-adb daemon [start|stop|status]\n  \
                                    Run/manage resident zero-fork host daemon (RAM device cache + warm agent sockets)\n  \
           box-adb record [start|stop|status|show|clear]\n  \
                                    Record device action steps to JSONL for later replay\n  \
           box-adb replay [file] [--exact|--semantic] [--dry-run]\n  \
                                    Replay recorded steps, re-resolving tap targets by UI identity\n  \
           box-adb init <zsh|bash|powershell>\n  \
                                    Print zero-fork shell integration hook (eval \"$(box-adb init zsh)\")\n  \
           box-adb mcp              Run MCP stdio server (30 AI agent tools)\n  \
           box-adb mirror [opts]    Screen mirror with mouse/keyboard/audio (macOS/Windows/Linux via sibling box-mirror)\n  \
           box-adb agent-info       Print embedded Android agent build ID\n  \
           box-adb --box-help       Show this Box help without invoking Platform Tools adb\n  \
           box-adb --box-version    Show box-adb version\n\n\
         Drop-in ADB & alias features:\n  \
           box-adb -s <alias> <adb-cmd>      Auto-resolves saved device aliases before calling adb\n  \
           box-adb -s <target> device|mirror Target a device before device/mirror subcommands\n  \
           box-adb tcpip [port] | usb       Switch adbd to TCP (wireless) or USB mode natively\n\n\
         Environment:\n  \
           BOX_ADB_ADB_PATH         Override path to Platform Tools adb executable\n  \
           BOX_ADB_MIRROR_PATH      Override path to sibling box-mirror executable\n\n\
         All other commands pass through directly to Platform Tools adb.\n",
        env!("CARGO_PKG_VERSION")
    );
}

pub(crate) const RECORD_HELP: &str = "Usage: box-adb record <start [file|--file PATH]|stop|status|show [file] [--last N] [--raw]|clear [file]>\n\
Record device action steps to JSONL so a workflow can be replayed or optimized later.\n\
  start   Begin recording (default: ~/.config/box-adb/actions.jsonl)\n\
  stop    Stop recording (the JSONL file is kept)\n\
  status  Show whether recording is on, the file, step count and size\n\
  show    Print recorded steps (or the raw JSONL with --raw)\n\
  clear   Delete the recording file\n\
Env: BOX_ADB_RECORD=1|0|<path> overrides the saved state for one command.";

pub(crate) const REPLAY_HELP: &str = "Usage: box-adb replay [file] [--exact|--semantic] [--dry-run] [--keep-going] [--from N] [--to N] [--delay MS] [--quiet] [--json]\n\
Re-run recorded device action steps.\n\
Mode switches use the recorded ADB server and device serial. Re-record older tcpip or usb steps missing either value.\n\
UI wait/expect checks require a TCP ADB server. Guarded Unix socket steps fail before running.\n\
  --semantic     Re-resolve recorded tap/long-press targets by UI identity (default)\n\
  --exact        Reuse recorded coordinates verbatim\n\
  --dry-run      Print the steps without touching the device\n\
  --keep-going   Continue after a failing step\n\
  --from/--to    Replay a 1-based step range\n\
  --delay MS     Sleep between steps\n\
  --json         Print a machine-readable summary";

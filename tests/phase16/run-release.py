#!/usr/bin/env python3
"""Verify a packaged box-adb on an explicitly selected Android test device."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "phase14-15"))
from run import COMPONENT, Mcp, PACKAGE, retry


def run(args):
    binary = args.binary.resolve()
    serial = args.serial
    platform_adb = shutil.which("adb")
    if platform_adb is None:
        raise RuntimeError("Platform Tools adb is required")

    def adb(*words, check=True, raw=False):
        result = subprocess.run([platform_adb, "-s", serial, *words],
                                capture_output=True, check=check, timeout=30)
        return result.stdout if raw else result.stdout.decode()

    def shell(*words, check=True):
        return adb("shell", shlex.join(words), check=check).strip()

    def forwards():
        output = subprocess.check_output([platform_adb, "forward", "--list"], text=True, timeout=10)
        return {tuple(line.split()) for line in output.splitlines() if line.strip()}

    def processes():
        rows = adb("shell", "ps -A -o PID,ARGS").splitlines()[1:]
        return {int(pid): cmd.split() for pid, cmd in (row.strip().split(None, 1) for row in rows if row.strip())}

    agent_id = subprocess.check_output([binary, "agent-info"], text=True, timeout=10).strip().split("=", 1)[1]
    assert re.fullmatch(r"[0-9a-f]{24}", agent_id), agent_id
    ctrl = f"box_adb_{agent_id}_ctrl"
    remote = [f"/data/local/tmp/box-adb-{agent_id}.{ext}" for ext in ("dex", "so")]
    lock = f"/data/local/tmp/{ctrl}.lock"
    for path in (*remote, lock):
        present = adb("shell", f"test -e {shlex.quote(path)} && echo yes", check=False).strip()
        assert present != "yes", f"start with the test agent absent: {path}"
    assert not adb("shell", "pm", "path", PACKAGE, check=False).strip().startswith("package:"), (
        "the test fixture is already installed"
    )
    original_forwards = forwards()
    original_processes = processes()
    previous = re.search(r"(?:topResumedActivity|mResumedActivity)[^\n]*?\bu\d+\s+(\S+/\S+)",
                         adb("shell", "dumpsys", "activity", "activities"))
    clipboard = None
    fixed = False

    with tempfile.TemporaryDirectory(prefix="box-adb-phase16-") as temporary:
        work = Path(temporary)
        home = work / "home"
        home.mkdir()
        env = {"HOME": str(home), "BOX_ADB_ADB_PATH": platform_adb}
        alias = "phase16"
        backup = {}
        legacy_config = home / ".config/box-remote"

        def call_host(argv, *, check=True):
            return subprocess.run(argv, cwd=work, env={**os.environ, **env}, check=check,
                                  capture_output=True, timeout=30)

        def read_state():
            return json.loads(adb("exec-out", "run-as", PACKAGE, "cat", "files/state.json"))

        for argv in (
            ("version",), ("devices", "-l"),
            ("-s", serial, "shell", "printf out; printf err >&2; exit 7"),
        ):
            direct = call_host([Path(platform_adb).resolve(), *argv], check=False)
            adapted = call_host([binary, *argv], check=False)
            assert (direct.returncode, direct.stdout, direct.stderr) == (
                adapted.returncode, adapted.stdout, adapted.stderr
            ), (argv, direct, adapted)

        try:
            if "Success" not in adb("install", "-t", str(args.apk.resolve())):
                raise RuntimeError("fixture installation failed")
            fixed = True
            if args.case == "upgrade":
                legacy_config.mkdir(parents=True)
                for name in ("classes.dex", "libbox_device_agent.so"):
                    shutil.copy2(args.legacy_config / name, legacy_config / name)
                (legacy_config / "devices.conf").write_text(f"{alias}={serial}\n")
                backup = {p: p.read_bytes() for p in legacy_config.iterdir()}
                with Mcp(args.legacy_mcp.resolve(), cwd=work, **env) as legacy:
                    status = legacy.tool(serial, "box_device_status")
                    assert status["transport"] == "fast_socket", status
                    assert any(row[0] == serial and row[2] == "localabstract:pixel5_remote_ctrl"
                               for row in forwards())
                    clipboard = legacy.tool(serial, "box_clipboard", get=True)["text"]
                call_host([binary, "device", "upgrade-agent", alias])
                assert all("pixel5_remote_ctrl" not in words or "com.pixel5remote.Server" not in words
                           for words in processes().values())

            # Exercise the actual installer separately from the device home used below.
            install_home = work / "install"
            installed = call_host(
                ["env", f"HOME={install_home}", f"BOX_ADB_INSTALL_BINARY={binary}",
                 str(Path(__file__).resolve().parents[2] / "install-opencode-mcp.sh")]
            )
            assert b'"name":"box-device-mcp"' in installed.stdout
            legacy_cli = install_home / "bin/box-device-cli"
            assert legacy_cli.is_symlink()
            assert b"box-device-cli 0.2.0" in call_host([legacy_cli, "--version"]).stdout

            with Mcp(binary, args=("mcp",), cwd=work, **env) as live:
                if clipboard is None:
                    clipboard = live.tool(serial, "box_clipboard", get=True)["text"]
                shell("am", "start", "-W", "-n", COMPONENT, "--es", "initial", "phase16 initial")
                retry(read_state, lambda data: data["text"] == "phase16 initial")
                sample = f"Box ADB {args.case} tiếng Việt ✨"
                selector = alias if args.case == "upgrade" else serial
                # Upgrades exercise the old CLI name with the existing HOME and alias.
                cli = [legacy_cli] if args.case == "upgrade" else [binary, "device"]
                call_host([*cli, "type", sample, "--clear", selector])
                state = retry(read_state, lambda data: data["text"] == sample)
                status = live.tool(serial, "box_device_status")
                assert status["serial"] == serial and status["transport"] == "fast_socket", status
                snapshot = live.tool(serial, "box_ui_snapshot", refresh=True)
                assert snapshot["transport"] == "fast_socket" and snapshot["active_package"] == PACKAGE, snapshot
                assert any(node["text"] == sample for node in snapshot["nodes"]), snapshot
                assert any(row[0] == serial and row[2] == f"localabstract:{ctrl}" for row in forwards())
                if args.case == "upgrade":
                    assert any(row[0] == serial and row[2] == "localabstract:pixel5_remote_ctrl"
                               for row in forwards())
                blob_hash = hashlib.sha256()
                for path, mode in zip(remote, ("644", "755")):
                    assert shell("stat", "-c", "%a", path) == mode
                    data = adb("exec-out", "cat", path, raw=True)
                    blob_hash.update(len(data).to_bytes(8, "big"))
                    blob_hash.update(data)
                assert blob_hash.hexdigest()[:24] == agent_id
                assert all(p.read_bytes() == data for p, data in backup.items())
                live.tool(serial, "box_clipboard", set=clipboard)
                clipboard = None

            assert not any(row[0] == serial and row[2] == f"localabstract:{ctrl}" for row in forwards()), (
                "embedded MCP forward still present after closing stdio"
            )
            assert original_forwards <= forwards(), "pre-existing ADB forward disappeared"
            print(json.dumps({
                "case": args.case, "serial": serial, "model": status["model"], "result": "pass",
                "agent_id": agent_id, "transport": status["transport"], "text": state["text"],
                "preserved_legacy_files": len(backup), "legacy_launcher": args.case == "upgrade",
            }, ensure_ascii=False))
        finally:
            if clipboard is not None:
                try:
                    with Mcp(binary, args=("mcp",), cwd=work, **env) as live:
                        live.tool(serial, "box_clipboard", set=clipboard)
                except (RuntimeError, KeyError, OSError, subprocess.SubprocessError) as error:
                    print(f"clipboard cleanup: {error}", file=sys.stderr)
            if fixed:
                adb("uninstall", PACKAGE, check=False)
            if previous:
                shell("am", "start", "-n", previous.group(1), check=False)
            for row in forwards() - original_forwards:
                if row[0] == serial and row[2] in (
                    f"localabstract:{ctrl}", "localabstract:pixel5_remote_ctrl"
                ):
                    adb("forward", "--remove", row[1], check=False)
            for pid, words in processes().items():
                if pid not in original_processes and (
                    ctrl in words or ("pixel5_remote_ctrl" in words and "com.pixel5remote.Server" in words)
                ):
                    shell("kill", str(pid), check=False)
            shell("rm", "-f", *remote, lock, check=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--case", choices=("clean", "upgrade"), required=True)
    parser.add_argument("--legacy-mcp", type=Path, default=Path.home() / "bin/box-device-mcp")
    parser.add_argument("--legacy-config", type=Path, default=Path.home() / ".config/box-remote")
    run(parser.parse_args())

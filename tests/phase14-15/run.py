#!/usr/bin/env python3
"""E2E against a deployed MCP binary and an explicitly selected Android serial."""
import argparse
import json
import os
from pathlib import Path
import re
import select
import shlex
import subprocess
import tempfile
import time

PACKAGE = "com.pixel5remote.phase15fixture"
COMPONENT = PACKAGE + "/.FixtureActivity"
TITLE = "BOX REMOTE FIXTURE ACTIVE"
SAMPLE_TEXT = "Box Remote kiểm tra tiếng Việt ✨"


class ToolError(RuntimeError):
    pass


class Mcp:
    def __init__(self, binary, *, args=(), cwd=None, **mode):
        self.process = subprocess.Popen(
            [str(binary), *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1, env={**os.environ, **mode}, cwd=cwd,
        )
        self.id = 0

    def __enter__(self):
        self.request("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                   "clientInfo": {"name": "phase14-15-e2e", "version": "1"}})
        return self

    def __exit__(self, *_):
        self.process.stdin.close()
        self.process.wait(timeout=20)
        self.process.stdout.close()

    def request(self, method, params=None):
        self.id += 1
        assert self.process.stdin and self.process.stdout
        req = {"jsonrpc": "2.0", "id": self.id, "method": method, "params": params or {}}
        print(json.dumps(req), file=self.process.stdin, flush=True)
        if not select.select([self.process.stdout], [], [], 60)[0]:
            raise RuntimeError(f"{method} timed out")
        result = json.loads(self.process.stdout.readline())
        assert result["id"] == self.id
        return result["result"]

    def tool(self, serial, name, *, error=False, **args):
        result = self.request("tools/call", {"name": name, "arguments": {"serial": serial, **args}})
        message = result["content"][0]["text"]
        if result.get("isError"):
            if error:
                return message
            raise ToolError(message)
        if error:
            raise AssertionError(f"{name} unexpectedly succeeded")
        return json.loads(message)


def retry(function, condition=lambda result: result, seconds=10, context="condition"):
    deadline = time.monotonic() + seconds
    last = None
    while True:
        try:
            result = function()
            if isinstance(result, dict):
                last = {k: result[k] for k in (
                    "key_code", "key_meta", "last_x", "last_y", "gesture_ms", "hold",
                    "hold_menu_open", "touch_action",
                ) if k in result}
            if condition(result):
                return result
        except (ToolError, json.JSONDecodeError, subprocess.CalledProcessError):
            pass
        if time.monotonic() >= deadline:
            suffix = f"; last fixture state: {last}" if last else ""
            raise AssertionError(f"{context} was not observed{suffix}")
        time.sleep(0.25)


def run(adr, binary, apk, only):
    results = {}

    def adb(*args, check=True):
        return subprocess.run(["adb", "-s", adr, *args], text=True, capture_output=True,
                              check=check, timeout=30).stdout

    def shell(*args):
        return adb("shell", shlex.join(args)).strip()

    def state():
        return json.loads(adb("exec-out", "run-as", PACKAGE, "cat", "files/state.json"))

    def launch(value=None):
        args = ["am", "start", "-W", "-n", COMPONENT]
        if value:
            args.extend(["--es", "initial", value])
        shell(*args)
        retry(state, lambda data: not value or data["text"] == value)

    def case(case_id, function):
        if only and case_id not in only:
            return
        try:
            observed = function()
            results[case_id] = {"result": "pass", "observed": observed}
        except (AssertionError, ToolError, KeyError, RuntimeError, OSError,
                subprocess.SubprocessError, ValueError) as exc:
            results[case_id] = {"result": "failed", "reason": str(exc) or type(exc).__name__}
        print(json.dumps({"serial": adr, "case": case_id, **results[case_id]}, ensure_ascii=False),
              flush=True)

    if adb("shell", "pm", "path", PACKAGE, check=False).strip().startswith("package:"):
        raise RuntimeError("a pre-existing test package is installed; leave it in place")
    previous = re.search(r"(?:topResumedActivity|mResumedActivity)[^\n]*?\bu\d+\s+(\S+/\S+)",
                         adb("shell", "dumpsys", "activity", "activities"))
    clipboard = None
    fixture_installed = False
    try:
        if "Success" not in adb("install", "-t", str(apk)):
            raise RuntimeError("fixture installation did not report success")
        fixture_installed = True
        with Mcp(binary) as live, Mcp(binary, BOX_REMOTE_ADB_ONLY="1", BOX_REMOTE_READ_ONLY_SHELL="1") as fallback:
            def call(name, **args):
                return live.tool(adr, name, **args)

            def adb_call(name, **args):
                return fallback.tool(adr, name, **args)

            def verify_catalog():
                tool_names = {t["name"] for t in live.request("tools/list")["tools"]}
                assert {"box_clipboard", "box_screen", "box_text", "box_intent", "box_fs_push"} <= tool_names
                scoped = {t["name"] for t in fallback.request("tools/list")["tools"]}
                assert "box_shell" not in scoped and "box_shell_ro" in scoped
                return len(tool_names)

            def verify_device():
                result = call("box_device_status")
                model = shell("getprop", "ro.product.model")
                assert result["serial"] == adr and result["model"] == model, result
                assert result["transport"] == "fast_socket", result
                return result

            case("T14-05", verify_catalog)
            case("T15-11", verify_device)
            try:
                clipboard = call("box_clipboard", get=True)["text"]
            except (ToolError, KeyError):
                pass

            launch()
            viewport = shell("wm", "size")
            width, height = (int(n) for n in re.findall(r"(\d+)x(\d+)", viewport)[-1])

            def screenshot(use, expected):
                from PIL import Image

                observed = []
                with tempfile.TemporaryDirectory() as tmp:
                    for limit in (0, 720):
                        dest = str(Path(tmp) / f"frame{limit}.jpg")
                        response = use("box_screenshot", save_path=dest, **({"max_size": limit} if limit else {}))
                        with Image.open(dest) as image:
                            assert image.format == "JPEG", image.format
                            assert image.size == (response["width"], response["height"]), response
                            assert (image.size == (width, height) if not limit else max(image.size) <= limit), image.size
                        assert response["transport"] == expected, response
                        observed.append((response["width"], response["height"]))
                return observed

            def snapshot():
                shell("am", "start", "-W", "-a", "android.settings.SETTINGS")
                settings = retry(lambda: call("box_ui_snapshot", refresh=True),
                                 lambda data: data["active_package"] == "com.android.settings")
                launch()
                frame = retry(lambda: call("box_ui_snapshot", refresh=True),
                              lambda data: data["active_package"] == PACKAGE)
                nodes = [node["text"] for node in frame["nodes"]]
                assert TITLE in nodes and "BOX REMOTE HIDDEN NODE" not in nodes, nodes
                assert frame["refresh_applied"], frame
                cached = call("box_ui_snapshot")
                assert cached["active_package"] == PACKAGE
                return [settings["active_package"], frame["active_package"]]

            def text():
                if clipboard is None:
                    raise AssertionError("could not save the original clipboard before replacing it")
                launch("replace fixture")
                result = call("box_text", text=SAMPLE_TEXT, clear_first=True)
                assert result["transport"] == "fast_socket", result
                retry(state, lambda data: data["text"] == SAMPLE_TEXT)
                return "Unicode text round trip"

            def ro_shell():
                cmd = "getprop ro.product.device"
                result = [use("box_shell_ro", cmd=cmd) for use in (call, adb_call)]
                assert [r["transport"] for r in result] == ["fast_socket", "adb_v2"], result
                assert all(r["output"].strip() == shell("getprop", "ro.product.device") for r in result)
                for use in call, adb_call:
                    use("box_shell_ro", cmd="wm size reset", error=True)
                adb_call("box_shell", cmd=cmd, error=True)
                return "fast_socket, adb and read-only policy"

            def intent():
                call("box_intent", action="android.intent.action.VIEW", data="boxfixture://open/path",
                     component=COMPONENT, extras={"name": "thử nghiệm", "count": 42, "enabled": True})
                observed = retry(state, lambda data: data["name"] == "thử nghiệm")
                assert (observed["uri"], observed["count"], observed["enabled"]) == ("boxfixture://open/path", 42, True)
                call("box_intent", action="unsupported", error=True)
                call("box_intent", component=PACKAGE + "/.NotAnActivity", error=True)
                return "string/int/bool extras and missing-activity failure"

            def keys():
                if clipboard is None:
                    raise AssertionError("could not save the original clipboard before replacing it")
                launch("keyboard fixture")
                for use in (call, adb_call):
                    mode = "fast_socket" if use is call else "adb"
                    started = state()["updated"]
                    use("box_key", keycode=29, modifiers=["ctrl", "shift"])
                    retry(state, lambda data: data["updated"] > started and data["key_code"] == 29 and data["key_meta"] & 0x1001 == 0x1001,
                          context=f"{mode} Ctrl+Shift+A")
                    use("box_key", keycode=29, modifiers=["ctrl"])
                    use("box_key", keycode=31, modifiers=["ctrl"])
                    retry(lambda: call("box_clipboard", get=True), lambda data: data["text"] == "keyboard fixture",
                          context=f"{mode} copy")
                    use("box_key", keycode=122)
                    use("box_key", keycode=50, modifiers=["ctrl"])
                    retry(state, lambda data: data["text"] == "keyboard fixturekeyboard fixture",
                          context=f"{mode} paste")
                    launch("keyboard fixture")
                return "Ctrl+Shift, Ctrl+A/C/V on both transports"

            def gestures():
                launch()
                tree = retry(lambda: call("box_ui_snapshot", refresh=True),
                             lambda t: t["active_package"] == PACKAGE
                             and any(n["text"] == "BOX REMOTE GESTURE AREA" for n in t["nodes"]),
                             context="gesture area")
                x, y = next(n["center"] for n in tree["nodes"] if n["text"] == "BOX REMOTE GESTURE AREA")
                samples = {}
                for use, expected in ((call, "fast_socket"), (adb_call, "adb")):
                    samples[expected] = []
                    for ms in (230, 410):
                        last = state()["updated"]
                        answer = use("box_swipe", **{"from": {"x": x - 50, "y": y},
                                                     "to": {"x": x + 50, "y": y + 10},
                                                     "duration_ms": ms})
                        assert answer["transport"] == expected
                        got = retry(state, lambda data: data["updated"] > last and abs(data["last_x"] - (x + 50)) <= 2
                                    and abs(data["last_y"] - (y + 10)) <= 2,
                                    context=f"{expected} {ms} ms swipe end")
                        elapsed = got["gesture_ms"]
                        assert abs(elapsed - ms) < 120, (expected, ms, elapsed)
                        samples[expected].append(elapsed)
                    use("box_long_press", x=x, y=y, duration_ms=650)
                    retry(state, lambda data: data["hold"] and data["hold_menu_open"],
                          context=f"{expected} long-press menu")
                    shell("input", "keyevent", "KEYCODE_BACK")
                    retry(state, lambda data: not data["hold_menu_open"], context="menu dismissal")
                    direction = use("box_swipe", direction="up", duration_ms=300)
                    assert direction["from"] == [width // 2, height * 3 // 4], direction
                    assert direction["to"] == [width // 2, height // 4], direction
                    retry(state, lambda data: abs(data["last_y"] - height // 4) <= 2,
                          context=f"{expected} directional swipe")
                return samples

            def clipboard_roundtrip():
                if clipboard is None:
                    raise AssertionError("could not save the original clipboard before replacing it")
                launch("erase")
                call("box_clipboard", set="")
                assert call("box_clipboard", get=True)["text"] == ""
                updated = call("box_clipboard", set=SAMPLE_TEXT, get=True)
                assert updated["text"] == SAMPLE_TEXT
                call("box_key", keycode=29, modifiers=["ctrl"])
                call("box_clipboard", set=SAMPLE_TEXT, paste=True)
                retry(state, lambda data: data["text"] == SAMPLE_TEXT, context="clipboard paste into editor")
                return "read empty, wrote UTF-8 and pasted"

            def push():
                dest = "/data/local/tmp/box-phase15-e2e-" + str(os.getpid())
                try:
                    with tempfile.TemporaryDirectory() as tmp:
                        source = Path(tmp) / "source.bin"
                        down = Path(tmp) / "output.bin"
                        content = bytes(range(256)) * 1600
                        source.write_bytes(content)
                        uploaded = call("box_fs_push", local_path=str(source), remote_path=dest)
                        assert uploaded["bytes"] == len(content), uploaded
                        call("box_fs_pull", remote_path=dest, save_path=str(down))
                        assert down.read_bytes() == content
                        with source.open("wb") as file:
                            file.truncate(64 * 1024 * 1024 + 1)
                        assert "64 MiB" in call("box_fs_push", local_path=str(source), remote_path=dest, error=True)
                        assert shell("stat", "-c", "%s", dest) == str(len(content))
                        return len(content)
                finally:
                    shell("rm", "-f", dest)

            def force_stop():
                shell("am", "start", "-W", "-n", COMPONENT, "--es", "seed", "keep-me")
                retry(state, lambda data: data["stored"] == "keep-me")
                call("box_device_force_stop", package=PACKAGE, error=True)
                call("box_device_force_stop", package=PACKAGE, confirm=True)
                launch()
                assert state()["stored"] == "keep-me"
                call("box_device_force_stop", package=PACKAGE, clear_data=True, error=True)
                assert state()["stored"] == "keep-me"
                call("box_device_force_stop", package=PACKAGE, clear_data=True, confirm=True)
                launch()
                assert state()["stored"] == ""
                return "foreground and clear confirmation, keep vs erase"

            def screen():
                previous_setting = shell("settings", "get", "global", "stay_on_while_plugged_in")
                with Mcp(binary) as scoped:
                    scoped.tool(adr, "box_screen", stay_awake=True)
                    assert shell("settings", "get", "global", "stay_on_while_plugged_in") == "7"
                    scoped.tool(adr, "box_screen", state="wake")
                    assert "mWakefulness=Awake" in shell("dumpsys", "power")
                assert shell("settings", "get", "global", "stay_on_while_plugged_in") == previous_setting
                # Exercise physical display power only with an active Android agent.
                assert call("box_device_status")["transport"] == "fast_socket"
                try:
                    assert call("box_screen", state="off")["transport"] == "fast_socket"
                finally:
                    call("box_screen", state="on")
                return {"stay_awake_original": previous_setting, "wake": "verified",
                        "physical_power": "SurfaceFlinger off and on verified"}

            case("T14-02", lambda: screenshot(call, "fast_socket"))
            case("T14-08", lambda: screenshot(adb_call, "screencap"))
            case("T14-04", snapshot)
            case("T15-02", gestures)
            case("T14-06", text)
            case("T15-04", ro_shell)
            case("T15-03", intent)
            case("T15-09", keys)
            case("T15-08", clipboard_roundtrip)
            case("T15-10", push)
            case("T15-05", force_stop)
            if clipboard is not None:
                try:
                    call("box_clipboard", set=clipboard)
                except ToolError as error:
                    results["clipboard_restore"] = {"result": "failed", "reason": str(error)}
            case("T15-06", screen)
    finally:
        if fixture_installed:
            adb("uninstall", PACKAGE, check=False)
        if previous:
            adb("shell", "am", "start", "-n", previous[1], check=False)
    return results


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--serial", required=True)
    parser.add_argument("--binary", type=Path, default=Path.home() / "bin/box-device-mcp")
    parser.add_argument("--apk", type=Path, default=Path("target/phase14-15/fixture/fixture.apk"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--only", nargs="+", help="run selected case IDs after fixture setup")
    args = parser.parse_args()
    results = run(args.serial, args.binary.resolve(), args.apk.resolve(), args.only)
    args.output.write_text(json.dumps({"serial": args.serial, "cases": results}, ensure_ascii=False, indent=2) + "\n")
    return int(any(case["result"] != "pass" for case in results.values()))


if __name__ == "__main__":
    raise SystemExit(main())

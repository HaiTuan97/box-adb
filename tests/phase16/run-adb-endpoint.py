#!/usr/bin/env python3
"""Verify a live Pixel through an isolated TCP relay to the local ADB server."""

import argparse
from contextlib import suppress
import json
import os
from pathlib import Path
import select
import socket
from socketserver import BaseRequestHandler, ThreadingTCPServer
import subprocess
import tempfile
import threading


class RelayHandler(BaseRequestHandler):
    def read_exact(self, size):
        data = bytearray()
        while len(data) < size:
            chunk = self.request.recv(size - len(data))
            if not chunk:
                break
            data.extend(chunk)
        return bytes(data)

    def handle(self):
        self.request.settimeout(10)
        header = self.read_exact(4)
        if not header:
            return
        command = self.read_exact(int(header, 16))
        self.server.requests.append(command.decode())
        with socket.create_connection(self.server.upstream, timeout=10) as upstream:
            upstream.sendall(header + command)
            peers = {self.request: upstream, upstream: self.request}
            readers = list(peers)
            while readers:
                ready, _, _ = select.select(readers, [], [], 30)
                if not ready:
                    return
                for source in ready:
                    try:
                        data = source.recv(65536)
                        if data:
                            peers[source].sendall(data)
                            continue
                    except (ConnectionResetError, BrokenPipeError):
                        return
                    with suppress(OSError):
                        peers[source].shutdown(socket.SHUT_WR)
                    readers.remove(source)


class Relay(ThreadingTCPServer):
    daemon_threads = True

    def __init__(self, upstream_port):
        self.upstream = ("127.0.0.1", upstream_port)
        self.requests = []
        super().__init__(("127.0.0.1", 0), RelayHandler)


def mcp_tool(binary, env, serial, name, **params):
    messages = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
         "params": {"name": name, "arguments": {"serial": serial, **params}}},
    ]
    result = subprocess.run([binary, "mcp"], env=env, check=True, capture_output=True,
                            text=True, timeout=35,
                            input="".join(json.dumps(message) + "\n" for message in messages))
    replies = {reply["id"]: reply["result"] for reply in map(json.loads, result.stdout.splitlines())}
    response = replies[2]
    assert not response.get("isError"), response
    return json.loads(response["content"][0]["text"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--model", default="Pixel 5")
    parser.add_argument("--adb-port", type=int, default=5037)
    options = parser.parse_args()
    binary = str(options.binary.resolve(strict=True))
    with tempfile.TemporaryDirectory(prefix="box-adb-endpoint-") as home, Relay(options.adb_port) as relay:
        thread = threading.Thread(target=relay.serve_forever)
        thread.start()
        try:
            port = relay.server_address[1]
            env = {**os.environ, "HOME": home}
            for key in ("ADB_SERVER_SOCKET", "ANDROID_ADB_SERVER_ADDRESS", "ANDROID_ADB_SERVER_PORT",
                        "ANDROID_SERIAL", "BOX_REMOTE_ADB_ONLY", "BOX_ADB_TRANSPORT"):
                env.pop(key, None)
            socket_env = {**env, "ADB_SERVER_SOCKET": f"tcp:127.0.0.1:{port}"}
            address_env = {**env, "ANDROID_ADB_SERVER_ADDRESS": "127.0.0.1",
                           "ANDROID_ADB_SERVER_PORT": str(port)}

            status = mcp_tool(binary, socket_env, options.serial, "box_device_status")
            assert status["model"] == options.model, status
            assert status["serial"] == options.serial and status["transport"] == "fast_socket", status
            check_forward(relay.requests, options.serial)
            relay.requests.clear()

            # KEYCODE_UNKNOWN has no assigned action. Exercise the agent action path
            # without opening an app or changing the user's text, settings or clipboard.
            action = mcp_tool(binary, address_env, options.serial, "box_key", keycode=0)
            assert action["serial"] == options.serial and action["transport"] == "fast_socket", action
            check_forward(relay.requests, options.serial)
            relay.requests.clear()

            for flag in ("--direct-usb", "--transport=legacy-cli"):
                result = subprocess.run([binary, "device", flag, "-s", options.serial, "status"],
                                        env=socket_env, capture_output=True, text=True, timeout=10)
                assert result.returncode != 0 and "only supported" in result.stderr, result
            assert not relay.requests, relay.requests
            print(f"{options.model}: both configured endpoints used fast_socket and cleaned up their forwards; "
                  "misplaced flags rejected before ADB")
        finally:
            relay.shutdown()
            thread.join()


def check_forward(commands, serial):
    prefix = f"host-serial:{serial}:"
    assert "host:devices-l" in commands, commands
    assert any(command.startswith(prefix + "forward:norebind:tcp:0;") for command in commands), commands
    assert any(command.startswith(prefix + "killforward:tcp:") for command in commands), commands


if __name__ == "__main__":
    main()

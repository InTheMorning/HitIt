#!/usr/bin/env python3
"""Isolated publisher metadata for ADR 0127 task 002 visual checks.

The fixture uses scratch configuration and command stubs. It creates no token.
"""

import argparse
import json
import os
from pathlib import Path
import sys
import time


def setup(root, producer):
    root.mkdir(parents=True, exist_ok=True)
    if any(root.iterdir()):
        raise SystemExit("The fixture folder must be empty.")
    for folder in ("bin", "config/hitit", "data", "cache", "music"):
        (root / folder).mkdir(parents=True)
    (root / "dj-grants-fixture").touch()
    config = (
        f'music_dir = {json.dumps(str(root / "music"))}\n'
        f'db_path = {json.dumps(str(root / "app.sqlite"))}\n'
        '[broadcast]\nselected_host = "Grant fixture"\n'
        '[[broadcast.hosts]]\nname = "Grant fixture"\ntransport = "local"\n'
        f'instance_name = "grant-fixture"\nproducer = "{producer}"\n'
    )
    (root / "config/hitit/config.toml").write_text(config)
    (root / "grants.json").write_text(json.dumps([{
        "grant_id": "fixture-dj", "label": "Fixture DJ",
        "issued_at": "2026-12-15T18:00:00Z", "expires_at": None,
    }]))
    (root / "targets.json").write_text(json.dumps({"targets": [{
        "name": "station", "event_id": "fixture-event",
        "token_file": "/srv/radio/primary.token", "stream_delay_secs": 0,
    }]}))
    for program in ("systemctl", "journalctl", "musicindex-live-publisher"):
        path = root / "bin" / program
        path.write_text(
            f'#!{sys.executable}\nimport os\n'
            f'os.execv({sys.executable!r}, [{sys.executable!r}, '
            f'{str(Path(__file__).resolve())!r}, "command", {str(root)!r}, '
            f'{program!r}, *__import__("sys").argv[1:]])\n'
        )
        path.chmod(0o700)
    print(root)


def command(root, program, args):
    if not (root / "dj-grants-fixture").is_file():
        raise SystemExit("The fixture marker is missing.")
    if program == "systemctl":
        print("LoadState=loaded\nActiveState=active\nSubState=running\nResult=success")
        return
    if program == "journalctl":
        print("The fixture has no service journal.")
        return
    if args == ["--version"]:
        print("musicindex-live-publisher fixture")
        return
    if args[:2] == ["target", "list"]:
        print((root / "targets.json").read_text())
        return
    if args[:1] != ["grant"]:
        raise SystemExit("The fixture refuses this publisher command.")
    time.sleep(1)
    operation = args[1]
    target = args[args.index("--target") + 1]
    grants_path = root / "grants.json"
    grants = json.loads(grants_path.read_text())
    result = {"target": target, "event_id": "fixture-event"}
    if operation == "list":
        result["grants"] = grants
    elif operation == "issue":
        now = time.time()
        stamp = lambda seconds: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(seconds))
        grant = {
            "grant_id": f"fixture-{time.time_ns()}",
            "label": args[args.index("--label") + 1],
            "issued_at": stamp(now),
            "expires_at": stamp(now + int(args[args.index("--expires") + 1])) if "--expires" in args else None,
        }
        grants.append(grant)
        result.update(grant)
        result["token_file"] = "/srv/radio/grants/fixture-dj.token"
        grants_path.write_text(json.dumps(grants))
    elif operation == "revoke":
        grant_id = args[args.index("--grant") + 1]
        grants_path.write_text(json.dumps([grant for grant in grants if grant["grant_id"] != grant_id]))
        result.update(grant_id=grant_id, revoked=True, end_block_served=False)
    else:
        raise SystemExit("The fixture refuses this grant command.")
    print(json.dumps(result))


def main():
    if len(sys.argv) > 4 and sys.argv[1] == "command":
        command(Path(sys.argv[2]), sys.argv[3], sys.argv[4:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("setup", "command", "run"))
    parser.add_argument("root", type=Path)
    parser.add_argument("args", nargs="*")
    parser.add_argument("--producer", choices=("liquidsoap", "mixxx"), default="liquidsoap")
    options = parser.parse_args()
    root = options.root.resolve()
    if options.action == "setup":
        setup(root, options.producer)
    elif options.action == "command":
        command(root, options.args[0], options.args[1:])
    else:
        if not (root / "dj-grants-fixture").is_file():
            raise SystemExit("The fixture marker is missing.")
        environment = dict(os.environ)
        environment.pop("WAYLAND_DISPLAY", None)
        environment.update(XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                           XDG_CACHE_HOME=str(root / "cache"), PATH=str(root / "bin") + os.pathsep + environment["PATH"])
        binary = Path(__file__).resolve().parents[2] / "target/debug/hitit"
        os.execve(binary, [str(binary)], environment)


if __name__ == "__main__":
    main()

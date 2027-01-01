#!/usr/bin/env python3
"""The core's commands with arguments, answers and refusals, written out by the released `ds` itself: never by hand.

    commands/write.py              writes commands/*.json from the `ds` on PATH
    commands/write.py --check      fails where that `ds` says something else than what is written
    commands/write.py --ds PATH    asks that `ds`

It asks a device made empty for this and thrown away after: nobody is signed in, no project is open, and the network is
pointed at a closed port. A plugin the program carries inside itself speaks for a deployment, not for the core: its
commands are left out, by the id the program says it carries.
"""
import argparse, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--ds", default=shutil.which("ds"))
    p.add_argument("--check", action="store_true")
    a = p.parse_args()
    if not a.ds:
        sys.exit("no `ds` here: install the released application, or say --ds PATH")
    with tempfile.TemporaryDirectory() as device:
        closed = "http://127.0.0.1:9"
        env = {k: v for k, v in os.environ.items() if not k.startswith("DS_")}
        env |= {"DS_STATE_DIR": device, "http_proxy": closed, "https_proxy": closed, "HTTP_PROXY": closed, "HTTPS_PROXY": closed}

        def ask(*words):
            got = subprocess.run([a.ds, *words, "--output", "json", "--language", "en"], env=env, capture_output=True, text=True)
            said = json.loads(got.stdout)
            if said.get("status") != "ok":
                sys.exit(f"`ds {' '.join(words)}` was refused: {got.stdout[:400]}")
            return said["data"]

        carried = {x["plugin"] for x in ask("plugin", "list")["plugins"]}
        ids = sorted(c["command"] for c in ask("catalog", "list")["commands"] if c["command"].split(".")[0] not in carried)
        files = {}
        for command in ids:
            said = ask("catalog", "describe", "--command", command)
            files.setdefault(command.split(".")[0], []).append({"usage": said.get("usage"), **said["descriptor"]})
        about = ask("help", "about")["sections"][0]["rows"]
        files = {f"{n}.json": v for n, v in files.items()}
        files["refusals.json"] = ask("help", "refusals")["refusals"]
        files["index.json"] = {
            "written_by": next(r["value"] for r in about if r["label"] == "Version"),
            "commands": len(ids),
            "namespaces": {n[:-5]: [c["id"] for c in v] for n, v in files.items() if n != "refusals.json"},
        }

    said = {n: json.dumps(v, ensure_ascii=False, indent=1) + "\n" for n, v in files.items()}
    there = {f.name: f.read_text() for f in HERE.glob("*.json")}
    if a.check:
        other = sorted(n for n in said.keys() | there.keys() if said.get(n) != there.get(n))
        if other:
            sys.exit(f"`ds` says something else than is written here: {', '.join(other)}")
    else:
        for name in there.keys() - said.keys():
            (HERE / name).unlink()
        for name, text in said.items():
            (HERE / name).write_text(text)
    print(f"{len(ids)} commands in {len(files) - 2} namespaces" + (", as written" if a.check else ""))


if __name__ == "__main__":
    main()

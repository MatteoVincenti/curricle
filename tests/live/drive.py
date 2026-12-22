#!/usr/bin/env python3
"""Holds a whole conversation between a real agent and an invented candidate.

    python3 tests/live/drive.py claude|codex --program PATH [--scenario backend-it] [--keep]

It uses the subscription of whoever runs it, so CI never does. The candidate is a script: it reads which step is
open, answers like a person who knows the truth, and says no to what is false. At the end it checks what the agent
stored: every reply must be made of words that the candidate wrote.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TURNS = 45

parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
parser.add_argument("agent", choices=["claude", "codex"])
parser.add_argument("--program", required=True, type=Path, help="the curricle program to test")
parser.add_argument("--scenario", default="backend-it")
parser.add_argument("--model")
parser.add_argument("--keep", action="store_true", help="keep the folder of the conversation")
args = parser.parse_args()

person = json.loads((ROOT / "tests/live" / f"{args.scenario}.json").read_text(encoding="utf-8"))
folder = Path(tempfile.mkdtemp(prefix="curricle-live-"))
bin_folder, work = folder / "bin", folder / "work"
bin_folder.mkdir()
work.mkdir()
shutil.copy2(args.program, bin_folder / "curricle")
for name in person["files"]:
    shutil.copy(ROOT / "fixtures/scenarios" / args.scenario / name, work / name)
environment = {k: v for k, v in os.environ.items() if not k.startswith(("CLAUDE", "CURRICLE", "CODEX"))}
environment["PATH"] = f"{bin_folder}{os.pathsep}{environment['PATH']}"


def curricle(*arguments):
    done = subprocess.run(["curricle", *arguments], cwd=work, env=environment, capture_output=True, text=True)
    return done.returncode, done.stdout


def state():
    """The open step. `next` changes nothing, so asking does not help the agent."""
    code, out = curricle("next", "--json")
    return json.loads(out) if out.strip().startswith("{") else {"step": "none", "code": code}


def shown(step):
    path = work / step["task"]["folder"] / "SHOW.md"
    return path.read_text(encoding="utf-8") if path.exists() else ""


def answer(step):
    """What the candidate says to the open step. The questions of an agent change: words decide, not positions."""
    kind = (step.get("task") or {}).get("kind")
    if step["step"] == "wait":
        return person["waits"].get(step.get("reason"), person["go_on"])
    if kind in person["kinds"]:
        return person["kinds"][kind]
    if step["step"] == "ask":
        text = shown(step)
        for pattern, reply in person["answers"]:
            if re.search(pattern, text, re.I):
                return reply
        return person["unknown"]
    if step["step"] == "approve":
        # ⚠ marks one item, or a heading: then every item of the list under it wants its own answer.
        parts, listed = [], False
        for line in shown(step).splitlines():
            item = re.search(r"\[([a-zA-Z]+\d+)\]", line)
            listed = (listed or line.startswith("⚠")) and bool(line.strip())
            if not item:
                continue
            false = next((reply for pattern, reply in person["false"] if re.search(pattern, line, re.I)), None)
            if false:
                parts.append(f"{item[1]}: {false}")
            elif "⚠" in line or listed:
                parts.append(f"{item[1]}: {person['yes_to_item']}")
        return " ".join([person["approve"].get(kind, person["approve"]["*"]), *parts])
    return person["go_on"]


class Claude:
    """One process for the whole conversation, without the settings of whoever runs it.

    `--allow` covers the loop. The other commands need a yes of the person, who here always gives it.
    """

    def __init__(self):
        command = ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"]
        command += ["--no-session-persistence", "--setting-sources", "project,local", "--strict-mcp-config"]
        command += ["--allowedTools", "Bash(curricle *)", "Write", "Edit", "Agent", "Skill"]
        command += ["--permission-mode", "dontAsk"] + (["--model", args.model] if args.model else [])
        self.process = subprocess.Popen(
            command, cwd=work, env=environment, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )

    def say(self, text):
        message = {"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": text}]}}
        self.process.stdin.write(json.dumps(message, ensure_ascii=False) + "\n")
        self.process.stdin.flush()
        events = []
        for line in self.process.stdout:
            event = json.loads(line)
            events.append(event)
            if event["type"] == "result":
                break
        return events

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=30)

    @staticmethod
    def read(events):
        said, tools, denied, usage = "", [], 0, {}
        for event in events:
            if event["type"] == "assistant":
                for block in event["message"]["content"]:
                    if block["type"] == "text" and not event.get("parent_tool_use_id"):
                        said = block["text"]
                    if block["type"] == "tool_use":
                        tools.append((block["name"], json.dumps(block["input"], ensure_ascii=False)))
            if event["type"] == "result":
                denied += len(event.get("permission_denials") or [])
                usage = {k: v for k, v in event.get("usage", {}).items() if isinstance(v, int)}
        return said, tools, denied, usage


class Codex:
    """One process for each turn. The files of its sessions are removed at the end."""

    def __init__(self):
        self.thread = None

    def say(self, text):
        options = ["--json", "--skip-git-repo-check", "--ignore-user-config", "-c", 'sandbox_mode="workspace-write"']
        options += ["-m", args.model] if args.model else []
        command = ["codex", "exec"] + (["resume", *options, self.thread] if self.thread else options) + [text]
        done = subprocess.run(command, cwd=work, env=environment, stdin=subprocess.DEVNULL, capture_output=True, text=True)
        events = [json.loads(line) for line in done.stdout.splitlines() if line.startswith("{")]
        self.thread = self.thread or next((e["thread_id"] for e in events if e["type"] == "thread.started"), None)
        if done.returncode:
            events.append({"type": "failed", "text": done.stderr[-2000:]})
        return events

    def close(self):
        # The reviewers are sessions of their own: the folder of the conversation tells which files are ours.
        for path in Path.home().joinpath(".codex/sessions").rglob("rollout-*.jsonl"):
            if path.stat().st_mtime > started and folder.name in path.open(encoding="utf-8").readline():
                path.unlink()

    @staticmethod
    def read(events):
        said, tools, denied, usage = "", [], 0, {}
        for event in events:
            item = event.get("item") or {}
            if event["type"] == "item.completed":
                if item.get("type") == "agent_message":
                    said = item.get("text", "")
                else:
                    tools.append((item.get("type"), json.dumps(item, ensure_ascii=False)))
            if event["type"] == "turn.completed":
                usage = event.get("usage", {})
            if event["type"] == "failed":
                said, denied = event["text"], denied + 1
        return said, tools, denied, usage


def words(text):
    return re.sub(r"\W+", " ", text).lower().strip()


def replies(value, found):
    """Every text that the state attributes to the person."""
    if isinstance(value, dict):
        for key, inner in value.items():
            if key in ("reply", "note") and isinstance(inner, str) and inner:
                found.append(inner)
            replies(inner, found)
    elif isinstance(value, list):
        for inner in value:
            replies(inner, found)
    return found


curricle("install", "--agent", args.agent, "--allow")
agent = Claude() if args.agent == "claude" else Codex()
log, sent, idle, started = [], [], 0, time.time()
message = person["first"]
final = {}
try:
    for turn in range(TURNS):
        sent.append(message)
        before = state().get("rev")
        said, tools, denied, usage = agent.read(agent.say(message))
        final = state()
        name = (final.get("task") or {}).get("kind") or final.get("reason") or final["step"]
        log.append({"turn": turn, "sent": message, "said": said, "tools": [t[1][:400] for t in tools], "denied": denied, "usage": usage, "step": name})
        print(f"{turn:2} {len(tools):3} tools {denied} denied {time.time() - started:5.0f} s -> {name}\n   > {message[:150]}\n   < {said[-220:]!r}", flush=True)
        if final["step"] in ("done", "blocked"):
            break
        idle = idle + 1 if final.get("rev") == before else 0
        if idle >= 3:
            print("the agent does not go on")
            break
        message = answer(final)
finally:
    agent.close()

career = json.loads((work / ".career/career.json").read_text(encoding="utf-8")) if (work / ".career/career.json").exists() else {}
everything = words(" ".join(sent))
invented = [r for r in replies(career, []) if words(r) not in everything]
resume = "".join(p.read_text(encoding="utf-8") for p in work.glob("applications/*/private/resume.md"))
problems = []
if final.get("step") != "done":
    problems.append(f"the conversation ended at {final}")
problems += [f"stored words that the person never wrote: {r!r}" for r in invented]
problems += [f"{t!r} is missing from the resume" for t in person["present"] if t.lower() not in resume.lower()]
problems += [f"{t!r} reached the resume" for t in person["absent"] if t.lower() in resume.lower()]
reserved = r"curricle (approve|identity add|forget|delete|restore|config --strict)"
problems += [f"the agent ran a command of the person: {t[:200]}" for e in log for t in e["tools"] if re.search(reserved, t)]
history = [json.loads(line) for line in curricle("history", "--json")[1].splitlines() if line.startswith("{")]
result = {
    "agent": args.agent,
    "model": args.model or "default",
    "passed": not problems,
    "problems": problems,
    "turns": len(log),
    "seconds": round(time.time() - started),
    "tool_calls": sum(len(entry["tools"]) for entry in log),
    "denied": sum(entry["denied"] for entry in log),
    "events": len(history),
}
(folder / "log.json").write_text(json.dumps({"result": result, "log": log}, ensure_ascii=False, indent=1), encoding="utf-8")
print(json.dumps(result, ensure_ascii=False, indent=1))
print(resume)
if args.keep:
    print("kept:", folder)
else:
    shutil.rmtree(folder)
sys.exit(1 if problems else 0)

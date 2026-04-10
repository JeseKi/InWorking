#!/usr/bin/env python3
import json
import os
import sys
import time
from pathlib import Path


def main() -> int:
    if len(sys.argv) != 2:
        return 1

    target = Path(sys.argv[1]).expanduser()
    target.parent.mkdir(parents=True, exist_ok=True)

    try:
        payload = json.load(sys.stdin)
    except Exception:
        return 0

    event = {
        "timestamp": int(time.time()),
        "session_id": payload.get("session_id", ""),
        "cwd": payload.get("cwd", ""),
        "hook_event_name": payload.get("hook_event_name", ""),
    }

    if not event["session_id"] or not event["cwd"] or not event["hook_event_name"]:
        return 0

    with target.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(event, ensure_ascii=False) + os.linesep)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())

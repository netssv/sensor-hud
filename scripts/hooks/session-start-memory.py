#!/usr/bin/env python3
"""Inject compact session memory on IDE/agent SessionStart."""

from pathlib import Path


def main() -> int:
    root = Path(__file__).resolve().parents[2]
    mem = root / "docs" / "SESSION_MEMORY.md"
    if mem.is_file():
        print(mem.read_text(encoding="utf-8").strip())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Validate <= 200-line modularity and docs/agent-architecture.json integrity."""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARCH_PATH = ROOT / "docs" / "agent-architecture.json"


def check_line_limits(max_lines: int) -> list[str]:
    errors: list[str] = []
    targets: list[Path] = []
    for sub, ext in [("src", "*.rs"), ("scripts", "*.py"), (".agents", "*.md"), ("docs", "*.md")]:
        base = ROOT / sub
        if base.is_dir():
            targets.extend(base.rglob(ext))
    readme = ROOT / "README.md"
    if readme.is_file():
        targets.append(readme)

    for path in sorted(set(targets)):
        lines = len(path.read_text(encoding="utf-8").splitlines())
        rel = path.relative_to(ROOT).as_posix()
        limit = 50 if rel == "docs/SESSION_MEMORY.md" else max_lines
        if lines > limit:
            errors.append(f"Line limit exceeded ({lines} > {limit}): {rel}")
    return errors


def check_architecture_graph() -> list[str]:
    errors: list[str] = []
    data = json.loads(ARCH_PATH.read_text(encoding="utf-8"))
    max_lines = int(data.get("lineLimit", 200))
    errors.extend(check_line_limits(max_lines))

    modules = {m["id"]: m for m in data.get("modules", [])}
    covered_files: set[str] = set()

    for mid, mod in modules.items():
        for rel in mod.get("files", []):
            covered_files.add(rel)
            if not (ROOT / rel).is_file():
                errors.append(f"Module '{mid}' references missing file: {rel}")

    for rs_file in sorted((ROOT / "src").rglob("*.rs")):
        rel = rs_file.relative_to(ROOT).as_posix()
        if rel not in covered_files:
            errors.append(f"Source file not registered in agent-architecture.json: {rel}")

    dep_edges = {(e["from"], e["to"]) for e in data.get("edges", []) if e.get("kind") == "dependency"}
    for mid, mod in modules.items():
        for dep in mod.get("dependsOn", []):
            if dep not in modules:
                errors.append(f"Module '{mid}' dependsOn unknown module '{dep}'")
            elif (mid, dep) not in dep_edges:
                errors.append(f"Missing dependency edge: {mid} -> {dep}")

    for edge in data.get("edges", []):
        if edge["from"] not in modules or edge["to"] not in modules:
            errors.append(f"Edge references unknown module: {edge}")

    for orch in data.get("orchestrators", []):
        if orch["module"] not in modules:
            errors.append(f"Orchestrator references unknown module: {orch['module']}")
        for coord in orch.get("coordinates", []):
            if coord not in modules:
                errors.append(f"Orchestrator '{orch['module']}' coordinates unknown '{coord}'")

    return errors


def main() -> int:
    if not ARCH_PATH.is_file():
        print(f"Missing architecture file: {ARCH_PATH}", file=sys.stderr)
        return 1
    errors = check_architecture_graph()
    if errors:
        for err in errors:
            print(f"[FAIL] {err}", file=sys.stderr)
        return 1
    print("[OK] Architecture graph and <= 200-line modularity verified.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""阶段 0.3 素材脚本：稳定 tag 的 xime.yaml 键路径差分。

用法：
    python3 scripts/research/version_diff.py <xime-repo> [--from v2.1.0] [--json]

- 仅处理稳定 tag（vN.N.N，排除 beta/alpha/rc/debug/nightly）。
- 键路径规则：dict 递归展开为 `a/b/c`；list 记为叶子节点（整段替换语义）。
- 输出与上一稳定 tag 的差分（+ 新增 / − 移除），即 docs/research/02-version-anchors.md。
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ASSET = "app/src/main/assets/xime.yaml"
STABLE = re.compile(r"^v\d+\.\d+\.\d+$")


def git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        check=True, capture_output=True, text=True,
    ).stdout


def stable_tags(repo: Path, include_unstable: bool = False) -> list[tuple[str, str]]:
    out = git(repo, "for-each-ref", "--sort=creatordate",
              "--format=%(refname:short)|%(creatordate:short)", "refs/tags")
    tags = []
    seen = set()
    for line in out.splitlines():
        name, date = line.split("|")
        if (STABLE.match(name) or (include_unstable and name not in ("nightly",) and "debug" not in name)) and name not in seen:
            seen.add(name)
            tags.append((name, date))
    return tags


def key_paths(yaml_text: str) -> set[str]:
    """不依赖 PyYAML 的键路径提取。

    规则：
    - 映射键：dict 节点递归展开为 `a/b/c`（父节点本身也记为叶子，便于观察结构引入）。
    - 列表：整体记为叶子（不展开元素），对应「整段替换」语义。
    """
    paths: set[str] = set()
    stack: list[tuple[int, str]] = []  # (indent, key)
    for raw in yaml_text.splitlines():
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        indent = len(raw) - len(raw.lstrip(" "))
        line = raw.strip()
        while stack and stack[-1][0] >= indent:
            stack.pop()
        if line.startswith("- ") or line == "-":
            continue  # list 元素：父路径已由列表键记录
        if ":" not in line:
            continue
        key, _, rest = line.partition(":")
        key = key.strip().strip("'\"")
        path = "/".join([k for _, k in stack] + [key])
        paths.add(path)
        if rest.strip() == "" or rest.strip().startswith("#"):
            stack.append((indent, key))  # 映射父节点
        # 标量/内联/列表：叶子，不入栈
    return paths


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("repo", type=Path)
    ap.add_argument("--from", dest="since", default="v3.3.0",
                    help="差分起点（含），默认 v3.3.0；只关心近期版本时用")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--include-unstable", action="store_true",
                    help="包含非稳定 tag（如 2.4.2-debug2），用于与 02 旧报告交叉核对")
    ap.add_argument("-o", "--out", type=Path)
    args = ap.parse_args()

    tags = stable_tags(args.repo, args.include_unstable)
    names = [t for t, _ in tags]
    if args.since not in names:
        print(f"warn: {args.since} 不在稳定 tag 中，取第一个不早于它的 tag", file=sys.stderr)
        args.since = next((n for n in names if n >= args.since), names[0])
    start = names.index(args.since)
    seq = tags[start:]

    rows = []
    prev_name, prev_date = seq[0]
    prev_paths = key_paths(git(args.repo, "show", f"{prev_name}:{ASSET}"))
    for name, date in seq[1:]:
        text = git(args.repo, "show", f"{name}:{ASSET}")
        cur = key_paths(text)
        if cur != prev_paths:
            rows.append({
                "from": prev_name, "from_date": prev_date,
                "to": name, "date": date,
                "added": sorted(cur - prev_paths),
                "removed": sorted(prev_paths - cur),
                "paths": len(cur),
            })
        prev_paths, prev_name, prev_date = cur, name, date

    if args.json:
        payload = json.dumps(rows, ensure_ascii=False, indent=1)
        if args.out:
            args.out.write_text(payload + "\n")
            print(f"wrote {args.out}")
        else:
            print(payload)
        return 0

    lines: list[str] = []
    base_text = git(args.repo, "show", f"{args.since}:{ASSET}")
    lines.append(f"## 基线 {args.since}（{tags[start][1]}）：{len(key_paths(base_text))} 个键路径\n")
    for r in rows:
        lines.append(f"## {r['from']} → {r['to']}（{r['date']}）")
        for p in r["added"]:
            lines.append(f"- + `{p}`")
        for p in r["removed"]:
            lines.append(f"- − `{p}`")
        lines.append("")
    out = "\n".join(lines)
    if args.out:
        args.out.write_text(collapse(out) + "\n")
        print(f"wrote {args.out}")
    else:
        print(collapse(out))
    return 0


def collapse(text: str) -> str:
    """折叠超长差分节：保留首 3 / 尾 3 项，中间以计数行代替（只压缩，不改语义）。"""
    parts = text.split("\n## ")
    out = []
    for p in parts:
        head, _, body = p.partition("\n")
        items = re.findall(r"^- ([+−]) `(.+?)`$", body, flags=re.M)
        if len(items) > 45:
            collapsed = [f"- {s} `{x}`" for s, x in items[:3]]
            rest = [f"- {s} `{x}`" for s, x in items[-3:]]
            collapsed.append(f"…（共 {len(items)} 项，完整清单见 `--json`）")
            collapsed += rest
            body = "\n".join(collapsed) + "\n"
        out.append(head + ("\n" + body if body else ""))
    return "\n## ".join(out)


if __name__ == "__main__":
    sys.exit(main())
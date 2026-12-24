#!/usr/bin/env python3
"""上游版本检查（阶段 1.2 SOP）：Xime 新 stable tag → 目录缺口 + 基座差分候选报告。

对比 `crates/xime-versions/catalog/versions.toml` 收录的版本与上游镜像的 stable tag：
1. 列出目录未收录的新 stable tag（alpha/beta/debug/nightly/无 v 前缀浮动标签忽略）；
2. 对每个新 tag 用 `version_diff.py` 生成基座 `xime.yaml` 键路径差分（相对上一已知版本）；
3. 输出 Markdown 候选报告（新条目底稿 + Feature 候选路径），供人工分类入库。

用法：
    python3 scripts/research/upstream_check.py ~/StudioProjects/Xime
    python3 scripts/research/upstream_check.py ~/StudioProjects/Xime -o /tmp/upstream-report.md
    python3 scripts/research/upstream_check.py ~/StudioProjects/Xime --json
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
CATALOG = REPO_ROOT / "crates/xime-versions/catalog/versions.toml"
VERSION_DIFF = REPO_ROOT / "scripts/research/version_diff.py"

# 浮动/调试标签忽略规则（03-version-feature-matrix §1）
STABLE_TAG = re.compile(r"^v\d+\.\d+\.\d+$")


def git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(repo), *args], capture_output=True, text=True, check=True
    ).stdout


def catalog_versions() -> list[str]:
    """从 versions.toml 提取 version 字段（无需 TOML 库）。"""
    text = CATALOG.read_text(encoding="utf-8")
    return re.findall(r'^version\s*=\s*"([^"]+)"', text, flags=re.M)


def parse_triplet(v: str) -> tuple:
    core = v.split("-")[0].split("+")[0]
    parts = core.split(".")
    return tuple(int(p) if p.isdigit() else 0 for p in (parts + ["0", "0"])[:3])


def stable_tags(repo: Path) -> list[str]:
    tags = git(repo, "tag", "--list").split()
    stable = [t for t in tags if STABLE_TAG.match(t)]
    stable.sort(key=lambda t: parse_triplet(t.lstrip("v")))
    return stable


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("repo", help="Xime 上游本地镜像路径")
    ap.add_argument("-o", "--out", help="报告输出路径（默认 stdout）")
    ap.add_argument("--json", action="store_true", help="JSON 输出")
    args = ap.parse_args()

    repo = Path(args.repo).expanduser().resolve()
    if not (repo / ".git").exists():
        print(f"错误：{repo} 不是 git 仓库", file=sys.stderr)
        return 2

    known = {v.lstrip("vV") for v in catalog_versions()}
    tags = stable_tags(repo)
    # 差分起点：目录内最新的「纯三段」稳定版本（排除快照伪版本）
    plain = [v for v in known if re.fullmatch(r"\d+\.\d+\.\d+", v)]
    latest_known = max(plain, key=parse_triplet) if plain else None
    lt = parse_triplet(latest_known) if latest_known else (0, 0, 0)
    # 候选 = 高于目录最新稳定版的 tag；更早未收录的只是历史锚点缺口，仅计数
    new_tags = [t for t in tags if parse_triplet(t.lstrip("vV")) > lt]
    uncataloged_old = [t for t in tags if t.lstrip("vV") not in known and parse_triplet(t.lstrip("vV")) <= lt]

    report: dict = {
        "repo": str(repo),
        "catalog": str(CATALOG.relative_to(REPO_ROOT)),
        "catalog_versions": len(known),
        "latest_known": latest_known,
        "new_tags": new_tags,
        "uncataloged_old_count": len(uncataloged_old),
        "diffs": {},
    }

    # 每个新 tag 相对「目录最新稳定版」做基座差分（version_diff 逐区段输出）
    if new_tags and latest_known:
        for tag in new_tags:
            out = subprocess.run(
                [
                    sys.executable,
                    str(VERSION_DIFF),
                    str(repo),
                    "--from",
                    f"v{latest_known}",
                    "--json",
                ],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
            report["diffs"][tag] = json.loads(out)

    if args.json:
        text = json.dumps(report, ensure_ascii=False, indent=2)
    else:
        lines = [
            "# 上游版本检查报告（upstream_check）",
            "",
            f"- 上游镜像：`{repo}`",
            f"- 目录：`{report['catalog']}`（{len(known)} 个版本，最新 `{latest_known}`；"
            f"未收录历史 tag {report['uncataloged_old_count']} 个）",
            f"- 新 stable tag（高于 {latest_known}）：{', '.join(f'`{t}`' for t in new_tags) or '（无）'}",
            "",
        ]
        for tag, segments in report["diffs"].items():
            lines += [
                f"## {tag}",
                "",
                f"相对 `v{latest_known}` 的基座差分（version_diff.py 逐区段）：",
                "",
            ]
            if not segments:
                lines += ["基座无变化（解析器/渲染层特性需 Kotlin 提交锚点）。", ""]
                continue
            for seg in segments:
                lines.append(
                    f"### {seg['from']} → {seg['to']}（{seg.get('date', '?')}，共 {seg.get('paths', '?')} 路径）"
                )
                lines.append("")
                for section, label in (("added", "新增"), ("removed", "移除")):
                    paths = seg.get(section) or []
                    if paths:
                        lines.append(f"{label} {len(paths)} 项：")
                        lines.append("")
                        lines += [f"- `{p}`" for p in paths[:60]]
                        if len(paths) > 60:
                            lines.append(f"- …共 {len(paths)} 项")
                        lines.append("")
        lines += [
            "## 入库 SOP（version-model §6）",
            "",
            "1. `version_diff.py` 全量重跑确认区段；",
            "2. 新 tag 提取基座快照 → `fixtures/xime/base/<version>/xime.yaml` + MANIFEST；",
            "3. 新增/变化字段建 Feature 条目（category/introduced_in/anchor_type/path_patterns）；",
            "4. `versions.toml` 新增条目并迁移 `latest`；",
            "5. `cargo test -p xime-versions` 校验完整性与覆盖。",
            "",
        ]
        text = "\n".join(lines)

    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
        print(f"已写入 {args.out}")
    else:
        print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
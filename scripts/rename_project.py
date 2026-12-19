#!/usr/bin/env python3
"""Renames the template for a new project (roadmap 9.4, docs/guides/rename-project.md).

    python3 scripts/rename_project.py --package com.example.shop --name "Shop Now" --dry-run
    python3 scripts/rename_project.py --package com.example.shop --name "Shop Now"

- The Kotlin base package `bd.kmp` becomes --package, and every `bd/kmp`
  source folder moves to match.
- The Android application id and iOS bundle id `bd.kmp.app` become --app-id
  (default: <package>.app), only where an id is meant: the Kotlin package of
  the app module follows --package.
- The display name `KMP.BD` becomes --name: apps, admin panel, landing page,
  emails and tests.

It changes the files git tracks, plus the git-ignored files inside the moved
folders. It never touches build output, this script, its test or the rename
guide. Run it on a clean working tree, so `git diff` shows what it did.
What it cannot do (Firebase files, icons, stores) is printed at the end.
"""

import argparse
import dataclasses
import os
import pathlib
import re
import subprocess
import sys
import unicodedata

OLD_PACKAGE = "bd.kmp"
OLD_APP_ID = "bd.kmp.app"
OLD_NAME = "KMP.BD"

ROOT = pathlib.Path(__file__).resolve().parent.parent
KEEP = {"scripts/rename_project.py", "scripts/test_rename_project.py", "docs/guides/rename-project.md"}
SKIP_DIRS = {".git", "build", "target", "node_modules", ".gradle", ".idea", ".kotlin", ".amper"}
BINARY_SUFFIXES = {".png", ".jpg", ".jpeg", ".webp", ".gif", ".ico", ".ttf", ".otf", ".jar", ".zip", ".dump"}

KOTLIN_KEYWORDS = {
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface",
    "is", "null", "object", "package", "return", "super", "this", "throw", "true", "try", "typealias",
    "typeof", "val", "var", "when", "while",
}

# `bd.kmp.app` as a whole token on a line that is not a package, import or
# Android namespace: an application or bundle id.
APP_ID_LINE = re.compile(r"^\s*(package|import|namespace:)\s")
APP_ID = re.compile(r"(?<![\w.])bd\.kmp\.app(?![\w.])")
PACKAGE = re.compile(r"(?<![\w.])bd\.kmp(?!\w)")
PATH = re.compile(r"(?<![\w])bd/kmp(?!\w)")
NAME = re.compile(r"(?<![\w.])KMP\.BD(?![\w])")
LEFTOVER = re.compile(r"(?<![\w.])bd\.kmp(?!\w)|(?<![\w])bd/kmp(?!\w)|(?<![\w.])KMP\.BD(?![\w])")


@dataclasses.dataclass(frozen=True)
class Names:
    package: str
    app_id: str
    name: str


@dataclasses.dataclass
class Report:
    moved_folders: list
    changed_files: list
    leftovers: list


def package_problem(package):
    parts = package.split(".")
    if len(parts) < 2:
        return "use a reverse domain with at least two parts, e.g. com.example"
    for part in parts:
        if not re.fullmatch(r"[a-z][a-z0-9_]*", part):
            return f"'{part}': each part starts with a lowercase letter, then lowercase letters, digits or _"
        if part in KOTLIN_KEYWORDS:
            return f"'{part}' is a Kotlin keyword"
    if package == OLD_PACKAGE or package.startswith(OLD_PACKAGE + "."):
        return f"that is the template's own package ({OLD_PACKAGE})"
    return None


def app_id_problem(app_id):
    problem = package_problem(app_id)
    if problem:
        return problem
    if "_" in app_id:
        return "iOS bundle ids cannot contain _"
    return None


def name_problem(name):
    if not name or name != name.strip():
        return "the name is empty or starts or ends with a space"
    if len(name) > 30:
        return "keep the name to 30 characters (it is the home screen label)"
    allowed = all(unicodedata.category(c)[0] in "LMN" or c in " .-_" for c in name)
    if not allowed:
        return "use letters, digits, spaces, '.', '-' or '_' (it goes into Kotlin, Rust, YAML, plist and HTML as is)"
    return None


def replace_text(text, names):
    lines = text.split("\n")
    for index, line in enumerate(lines):
        if not APP_ID_LINE.match(line):
            line = APP_ID.sub(names.app_id, line)
        line = PACKAGE.sub(names.package, line)
        line = PATH.sub(names.package.replace(".", "/"), line)
        lines[index] = NAME.sub(names.name, line)
    return "\n".join(lines)


def source_folders(root):
    """Every `<module>/<src or test folder>/bd/kmp`, outside build output."""
    found = []
    for current, dirs, _ in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        path = pathlib.Path(current)
        if path.name == "kmp" and path.parent.name == "bd":
            found.append(path)
            dirs[:] = []
    return found


def tracked_files(root):
    try:
        out = subprocess.run(
            ["git", "-C", str(root), "ls-files", "-z"], check=True, capture_output=True
        ).stdout.decode()
    except (OSError, subprocess.CalledProcessError):
        sys.exit("Run it inside the project's git repository.")
    return [root / name for name in out.split("\0") if name]


def is_text(path):
    if path.suffix.lower() in BINARY_SUFFIXES or not path.is_file() or path.is_symlink():
        return False
    with open(path, "rb") as file:
        return b"\0" not in file.read(8192)


def files_to_check(root, folders):
    files = set(tracked_files(root))
    for folder in folders:
        files.update(p for p in folder.rglob("*") if p.is_file())
    keep = {root / path for path in KEEP}
    return sorted(p for p in files if p not in keep and not (set(p.relative_to(root).parts) & SKIP_DIRS))


def rename(root, names, dry_run):
    root = pathlib.Path(root)
    folders = source_folders(root)
    new_parts = names.package.split(".")
    for folder in folders:
        target = folder.parent.parent.joinpath(*new_parts)
        if target.exists():
            sys.exit(f"{target.relative_to(root)} already exists: move it away first.")

    changed, leftovers = [], []
    for path in files_to_check(root, folders):
        if not is_text(path):
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        new_text = replace_text(text, names)
        if new_text != text:
            changed.append(path.relative_to(root).as_posix())
            if not dry_run:
                path.write_text(new_text, encoding="utf-8")
        if LEFTOVER.search(new_text):
            leftovers.append(path.relative_to(root).as_posix())

    moved = []
    for folder in folders:
        target = folder.parent.parent.joinpath(*new_parts)
        moved.append(f"{folder.relative_to(root).as_posix()} -> {target.relative_to(root).as_posix()}")
        if dry_run:
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        folder.rename(target)
        if not any(folder.parent.iterdir()):
            folder.parent.rmdir()  # the empty `bd`
    return Report(moved_folders=moved, changed_files=changed, leftovers=leftovers)


NEXT_STEPS = """\
Next, by hand (docs/guides/rename-project.md):
  1. Register {app_id} in the UAT and PROD Firebase projects and put the new
     google-services.json / GoogleService-Info.plist in config/<env>/.
  2. Supabase auth redirect: {app_id}://auth-callback (if you use Supabase).
  3. Set BASE_URL and WEB_URL in config/uat and config/prod/env.properties.
  4. python3 scripts/use_env.py uat
  5. A clean build (resource accessors are cached under the old package):
     ./kotlin clean && ./kotlin test -p jvm
  6. cd backend/rust-topcoat && cargo test --workspace
  7. Your own logo and icons: the app-graphics-generator skill.
Then commit. An app already in a store can never change its id.
"""


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--package", required=True, help="new Kotlin base package, e.g. com.example.shop")
    parser.add_argument("--name", required=True, help='display name, e.g. "Shop Now"')
    parser.add_argument("--app-id", help="Android application id and iOS bundle id (default: <package>.app)")
    parser.add_argument("--dry-run", action="store_true", help="show what would change, change nothing")
    args = parser.parse_args(argv)

    names = Names(package=args.package, app_id=args.app_id or f"{args.package}.app", name=args.name)
    for label, problem in [
        ("--package", package_problem(names.package)),
        ("--app-id", app_id_problem(names.app_id)),
        ("--name", name_problem(names.name)),
    ]:
        if problem:
            parser.error(f"{label}: {problem}")

    report = rename(ROOT, names, dry_run=args.dry_run)
    verb = "Would move" if args.dry_run else "Moved"
    print(f"{verb} {len(report.moved_folders)} source folders:")
    for line in report.moved_folders:
        print(f"  {line}")
    print(f"{'Would change' if args.dry_run else 'Changed'} {len(report.changed_files)} files.")
    if report.leftovers:
        print("Still naming the template (check them by hand):")
        for path in report.leftovers:
            print(f"  {path}")
    if not args.dry_run:
        print()
        print(NEXT_STEPS.format(app_id=names.app_id))
    return 1 if report.leftovers else 0


if __name__ == "__main__":
    sys.exit(main())

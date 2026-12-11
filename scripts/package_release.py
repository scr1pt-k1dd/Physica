#!/usr/bin/env python3
"""Package an already built, locally tested Linux aarch64 release executable."""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
TARGET = "aarch64-unknown-linux-gnu"
NOTICE_WORDS = ("license", "licence", "copying", "copyright", "notice", "unlicense")


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def dependency_notices(destination):
    metadata = json.loads(command(
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", TARGET,
    ))
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    pending = [next(p["id"] for p in packages.values()
                    if p["name"] == "physica-ui" and p["source"] is None)]
    included = set()
    while pending:
        package_id = pending.pop()
        if package_id in included:
            continue
        included.add(package_id)
        for dependency in nodes[package_id]["deps"]:
            if any(kind["kind"] != "dev" for kind in dependency["dep_kinds"]):
                pending.append(dependency["pkg"])

    notices = [
        "Third-party Rust packages in the native dependency graph, including build tools.",
        "Package declarations and upstream notice files are retained below.",
        "For crates offering Apache-2.0 as an alternative, that license is available",
        "in LICENSE-APACHE. Font and other additional notices remain applicable.",
        "System libraries and drivers are provided by the operating system.",
        "",
    ]
    records = []
    for package_id in sorted(included):
        package = packages[package_id]
        if package["source"] is None:
            continue
        if not package["license"] and not package["license_file"]:
            raise ValueError(f"Missing license declaration: {package['name']}")
        source = Path(package["manifest_path"]).parent
        record = {key: package[key] for key in (
            "name", "version", "license", "repository", "authors",
        )}
        record["source"] = f"https://crates.io/crates/{package['name']}/{package['version']}"
        records.append(record)
        notices.extend(["=" * 72, json.dumps(record, ensure_ascii=False, indent=2)])
        files = set()
        for path in source.rglob("*"):
            name = path.name.lower()
            if path.is_file() and (
                any(word in name for word in NOTICE_WORDS)
                or name in ("ofl.txt", "ufl.txt", "hack-regular.txt", "egui-icons.txt")
            ):
                files.add(path)
        if package["license_file"]:
            files.add(source / package["license_file"])
        # Retain the crate's own description when publication omitted license files.
        if not files:
            files.update(source.glob("README*"))
        for path in sorted(files):
            if not path.resolve().is_relative_to(source.resolve()):
                raise ValueError(f"Notice outside package: {path}")
            notices.extend([
                f"\n--- {package['name']}/{path.relative_to(source)} ---\n",
                path.read_text(encoding="utf-8"),
            ])
    (destination / "THIRD_PARTY_NOTICES.txt").write_text("\n".join(notices) + "\n")
    (destination / "DEPENDENCIES.json").write_text(json.dumps(records, indent=2) + "\n")
    return len(records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True,
                        help="Optimized physica-ui executable already smoke-tested on this host")
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    elf = binary.read_bytes()[:20]
    if elf[:6] != b"\x7fELF\x02\x01" or int.from_bytes(elf[18:20], "little") != 183:
        parser.error("This packager supports Linux aarch64 ELF executables only")
    if "host: " + TARGET not in command("rustc", "-vV"):
        parser.error("Run this native packager on an aarch64-unknown-linux-gnu host")
    if command("git", "status", "--porcelain", "--untracked-files=normal"):
        parser.error("Commit release sources and documentation before packaging")
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    version = manifest["workspace"]["package"]["version"]
    name = f"physica-{version}-linux-aarch64"
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f"{name}.tar.gz"
    checksums = output / "SHA256SUMS"
    if archive.exists() or checksums.exists():
        parser.error("Output files exist; choose a fresh --output directory")
    symbols = command("readelf", "--version-info", str(binary))
    glibc_versions = re.findall(r"GLIBC_(\d+(?:\.\d+)+)", symbols)
    glibc_minimum = max(glibc_versions, key=lambda v: tuple(map(int, v.split("."))))
    libraries = command("ldd", str(binary))
    if "not found" in libraries:
        parser.error("A directly linked system library is missing")
    with tempfile.TemporaryDirectory(prefix="physica-package-", dir=output) as temporary:
        package = Path(temporary) / name
        package.mkdir()
        shutil.copy2(binary, package / "physica-ui")
        (package / "physica-ui").chmod(0o755)
        for filename in ("README.md", "CHANGELOG.md", "LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(ROOT / filename, package / filename)
        for folder in ("docs", "examples", ".planning/reports"):
            shutil.copytree(ROOT / folder, package / folder)
        dependency_count = dependency_notices(package)
        build = {
            "version": version,
            "source_commit": command("git", "rev-parse", "HEAD"),
            "target": TARGET,
            "profile": "release",
            "rustc": command("rustc", "--version"),
            "minimum_glibc_symbol_version": glibc_minimum,
            "host_libc": command("getconf", "GNU_LIBC_VERSION"),
            "binary_sha256": digest(binary),
            "dependency_packages_including_build_tools": dependency_count,
            "signed": False,
        }
        (package / "BUILD_INFO.json").write_text(json.dumps(build, indent=2) + "\n")
        (package / "SYSTEM_LIBRARIES.txt").write_text(libraries + "\n")
        (package / "INSTALL.md").write_text(
            f"# Physica {version} preview — Linux ARM64\n\n"
            f"Requires aarch64 Linux and glibc {glibc_minimum} or newer.\n"
            "Tested on Arch Linux/Wayland; compatibility with other distributions\n"
            "and graphics drivers is not established by this package.\n\n"
            "Run `./physica-ui` in a graphical session. A working Vulkan/OpenGL\n"
            "driver, Wayland or X11, libxkbcommon, fontconfig and desktop file-dialog\n"
            "services are required at runtime. Direct ELF dependencies are recorded\n"
            "in SYSTEM_LIBRARIES.txt; other graphics/desktop libraries load dynamically.\n\n"
            "Open examples/oscillators/*.physica or examples/mechanics/*.physica.\n"
            "For examples/scenes/*.physica choose SCENE EDITOR, then Open scene.\n"
            f"Read docs/USER_GUIDE.md and docs/releases/v{version}.md. All output is simulated.\n"
            "This is an unsigned prerelease, with no installer or privileged changes.\n"
        )
        with tarfile.open(archive, "w:gz") as tar:
            tar.add(package, arcname=name)
    checksums.write_text(f"{digest(archive)}  {archive.name}\n")
    print(json.dumps({"archive": str(archive), "sha256": digest(archive),
                      "bytes": archive.stat().st_size, "build": build}, indent=2))


if __name__ == "__main__":
    main()

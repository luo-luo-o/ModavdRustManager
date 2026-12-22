#!/usr/bin/env python3
"""Package a built native GUI, not the upstream emulator. Python 3.9+, stdlib."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile

APP = "modavd-rust-manager"
DISPLAY = "ModAVD Rust Manager"
ROOT = Path(__file__).resolve().parents[1]
TARGETS = {
    f"{cpu}-{rust_os}": (os_name, arch)
    for cpu, arch in (("x86_64", "x64"), ("aarch64", "arm64"))
    for rust_os, os_name in (
        ("pc-windows-msvc", "windows"), ("apple-darwin", "macos"),
        ("unknown-linux-gnu", "linux"),
    )
}
NOTICE = re.compile(r"licen[cs]e|copyright|(?:^|[-_.])(copying|notice|ofl|ufl)(?:[-_.]|$)", re.I)
PROJECT_NOTICE = re.compile(r"^(licen[cs]e|copying|notice)(?:[.-].*)?$", re.I)
# cargo package bundles occasionally also contain source files named 'license'.
NOT_NOTICE = {".rs", ".c", ".h", ".ttf", ".otf", ".json", ".png", ".exe", ".dll"}
DESKTOP = """[Desktop Entry]
Type=Application
Name=ModAVD Rust Manager
Comment=Manage local ModAVD instances
Exec=modavd-rust-manager
Terminal=false
Categories=System;Utility;
"""


def validate_binary(path, target):
    """Reject swapped downloads (and the wrong executable format) before publishing."""
    system, arch = TARGETS[target]
    with path.open("rb") as f:
        h = f.read(64)
        ok = False
        if system == "windows" and len(h) == 64 and h[:2] == b"MZ":
            f.seek(struct.unpack_from("<I", h, 60)[0])
            pe = f.read(26)
            ok = (len(pe) == 26 and pe[:4] == b"PE\0\0"
                  and struct.unpack_from("<H", pe, 4)[0] == {"x64": 0x8664, "arm64": 0xaa64}[arch]
                  and struct.unpack_from("<H", pe, 24)[0] == 0x20B)
        elif system == "linux" and len(h) == 64:
            ok = (h[:7] == b"\x7fELF\x02\x01\x01" and struct.unpack_from("<H", h, 16)[0] in (2, 3)
                  and struct.unpack_from("<H", h, 18)[0] == {"x64": 62, "arm64": 183}[arch])
        elif system == "macos" and len(h) >= 32:
            ok = (h[:4] == b"\xcf\xfa\xed\xfe" and struct.unpack_from("<I", h, 12)[0] == 2
                  and struct.unpack_from("<I", h, 4)[0] == {"x64": 0x01000007, "arm64": 0x0100000C}[arch])
    if not ok:
        raise ValueError(f"{path} is not a {target} executable")


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def checksum_text(path, name):
    return f"{digest(path)}  {name}\n".encode("utf-8")


def metadata(target):
    result = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
        cwd=ROOT, stdout=subprocess.PIPE, check=True,
    )
    return json.loads(result.stdout)["packages"]


def copy_legal_files(packages, dest):
    notices = dest / "THIRD-PARTY"
    notices.mkdir(parents=True)
    rows = []
    for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if not p["source"]:
            continue
        base = Path(p["manifest_path"]).resolve().parent
        key = p["name"] + "-" + p["version"]
        files = {f for f in base.rglob("*") if NOTICE.search(f.name)
                 and f.suffix.lower() not in NOT_NOTICE and f.is_file()}
        if p["name"] == "epaint_default_fonts":
            files.update((base / "fonts").glob("*.txt"))
        if p.get("license_file"):
            files.add(base / p["license_file"])
        for f in files:
            src = f.resolve()
            if not src.is_relative_to(base) or not src.is_file():
                raise ValueError(f"invalid license file for {key}: {f}")
            out = notices / key / src.relative_to(base)
            out.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, out)
        rows.append(f"{key}\t{p.get('license') or ''}\t{p.get('repository') or ''}\n")
    (notices / "DEPENDENCIES.tsv").write_bytes("".join(rows).encode("utf-8"))
    shutil.copyfile(ROOT / "README.md", dest / "README.md")
    for f in ROOT.iterdir():
        if f.is_file() and PROJECT_NOTICE.fullmatch(f.name):
            shutil.copyfile(f, dest / f.name)


def stage(stage_root, binary, target, version, packages):
    system, _ = TARGETS[target]
    if system == "macos":
        bundle = stage_root / (DISPLAY + ".app")
        contents = bundle / "Contents"
        executable = contents / "MacOS" / APP
        docs = contents / "Resources"
        plist = {
            "CFBundleIdentifier": "io.github.luo-luo-o.modavdrustmanager",
            "CFBundleExecutable": APP, "CFBundleName": DISPLAY,
            "CFBundleDisplayName": DISPLAY, "CFBundlePackageType": "APPL",
            "CFBundleInfoDictionaryVersion": "6.0", "NSHighResolutionCapable": True,
            "CFBundleShortVersionString": version.split("-", 1)[0].split("+", 1)[0],
            "CFBundleVersion": version.split("-", 1)[0].split("+", 1)[0],
        }
        contents.mkdir(parents=True)
        (contents / "Info.plist").write_bytes(plistlib.dumps(plist))
    elif system == "linux":
        executable = stage_root / "bin" / APP
        docs = stage_root / "share" / "doc" / APP
        desktop = stage_root / "share" / "applications" / (APP + ".desktop")
        desktop.parent.mkdir(parents=True)
        desktop.write_bytes(DESKTOP.encode("utf-8"))
    else:
        executable = stage_root / (APP + ".exe")
        docs = stage_root
    docs.mkdir(parents=True, exist_ok=True)
    executable.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(binary, executable)
    executable.chmod(0o755)
    copy_legal_files(packages, docs)

    if system == "macos":
        # Ad-hoc signing on the official native runner binds Info.plist and resources.
        # No Developer ID, Gatekeeper trust, notarization or credentials are implied.
        if sys.platform != "darwin":
            raise ValueError("macOS .app packaging requires a native macOS runner for ad-hoc codesigning")
        subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", str(bundle)], check=True)
        subprocess.run(["codesign", "--verify", "--strict", str(bundle)], check=True)
    # Keep outside the sealed app bundle. Existing Windows in-ZIP checksum still works.
    (stage_root / "SHA256SUMS.txt").write_bytes(checksum_text(executable, executable.relative_to(stage_root).as_posix()))
    return executable


def archive(payload, destination, system, prefix, executable):
    files = sorted(p for p in payload.rglob("*") if p.is_file())
    if system == "linux":
        with destination.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as gz:
            with tarfile.open(fileobj=gz, mode="w") as tar:
                for p in files:
                    info = tarfile.TarInfo(prefix + "/" + p.relative_to(payload).as_posix())
                    info.mode = 0o755 if p == executable else 0o644
                    info.size = p.stat().st_size
                    with p.open("rb") as src:
                        tar.addfile(info, src)
    else:
        with zipfile.ZipFile(destination, "w") as z:
            for p in files:
                info = zipfile.ZipInfo(p.relative_to(payload).as_posix())
                info.create_system = 3
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = (stat.S_IFREG | (0o755 if p == executable else 0o644)) << 16
                with p.open("rb") as src, z.open(info, "w") as dst:
                    shutil.copyfileobj(src, dst)


def package(target, binary, version, output, packages):
    app_versions = [p["version"] for p in packages if p["name"] == APP and not p["source"]]
    if len(app_versions) != 1:
        raise ValueError("could not identify application version from Cargo.lock/metadata")
    app_version = app_versions[0]
    if not re.fullmatch(r"(v?[0-9][a-zA-Z0-9.+-]*|ci(?:-[a-zA-Z0-9.-]+)?)", version):
        raise ValueError(f"invalid version: {version}")
    if not version.startswith("ci") and version.lstrip("v") != app_version:
        raise ValueError(f"tag {version} does not match Cargo package {app_version}")
    validate_binary(binary, target)
    system, arch = TARGETS[target]
    prefix = f"{APP}-{version}-{system}-{arch}"
    name = prefix + (".tar.gz" if system == "linux" else ".zip")
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as temp:
        temp = Path(temp)
        payload = temp / "payload"
        executable = stage(payload, binary, target, app_version, packages)
        result = temp / name
        archive(payload, result, system, prefix, executable)
        checksum = temp / (name + ".sha256")
        checksum.write_bytes(checksum_text(result, name))
        os.replace(result, output / name)
        os.replace(checksum, output / checksum.name)
    return output / name


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    print(package(args.target, args.binary, args.version, args.output_dir, metadata(args.target)))

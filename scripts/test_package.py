"""Exercise package contents, arch validation and checksums without an emulator."""
import hashlib
from pathlib import Path
import plistlib
import stat
import struct
import tarfile
import tempfile
import unittest
from unittest import mock
import zipfile

import package


def header(target):
    system, arch = package.TARGETS[target]
    h = bytearray(128)
    if system == "linux":
        h[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<HH", h, 16, 3, {"x64": 62, "arm64": 183}[arch])
    elif system == "macos":
        h[:4] = b"\xcf\xfa\xed\xfe"
        struct.pack_into("<I", h, 4, {"x64": 0x01000007, "arm64": 0x0100000C}[arch])
        struct.pack_into("<I", h, 12, 2)
    else:
        h[:2] = b"MZ"
        struct.pack_into("<I", h, 60, 64)
        h[64:68] = b"PE\0\0"
        struct.pack_into("<H", h, 68, {"x64": 0x8664, "arm64": 0xaa64}[arch])
        struct.pack_into("<H", h, 88, 0x20B)
    return bytes(h)


class PackagingTests(unittest.TestCase):
    def setUp(self):
        td = tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        self.root = Path(td.name)
        self.exe = self.root / "native"
        self.out = self.root / "dist"
        dep = self.root / "dependency"
        (dep / "fonts").mkdir(parents=True)
        (dep / "LICENSE-APACHE").write_text("APACHE fixture", encoding="utf-8")
        (dep / "fonts/Hack-Regular.txt").write_text("Font fixture", encoding="utf-8")
        self.packages = [
            {"name": package.APP, "version": "0.1.0-beta.3", "source": None},
            {"name": "epaint_default_fonts", "version": "1", "source": "fixture",
             "manifest_path": str(dep / "Cargo.toml"), "license": "MIT", "repository": ""},
        ]

    def test_only_correct_system_and_cpu_accepted(self):
        for good in package.TARGETS:
            self.exe.write_bytes(header(good))
            for possible in package.TARGETS:
                with self.subTest(good=good, possible=possible):
                    if possible == good:
                        package.validate_binary(self.exe, possible)
                    else:
                        with self.assertRaises(ValueError):
                            package.validate_binary(self.exe, possible)
        self.exe.write_bytes(b"")
        with self.assertRaises(ValueError):
            package.validate_binary(self.exe, "x86_64-pc-windows-msvc")

    def test_no_artifacts_from_bad_version(self):
        self.exe.write_bytes(header("x86_64-pc-windows-msvc"))
        for version in ("v0.2.0", "../test", "ci/evil", ""):
            with self.subTest(version=version), self.assertRaises(ValueError):
                package.package("x86_64-pc-windows-msvc", self.exe, version, self.out, self.packages)
            self.assertFalse(self.out.exists())

    def test_six_unique_artifacts_modes_checksums_resources(self):
        for target, (system, arch) in package.TARGETS.items():
            with self.subTest(target=target):
                data = header(target)
                self.exe.write_bytes(data)
                # These are only test headers. CI packages a real Mach-O and uses real codesign.
                with mock.patch.object(package.sys, "platform", "darwin"), mock.patch.object(package.subprocess, "run") as run:
                    result = package.package(target, self.exe, "v0.1.0-beta.3", self.out, self.packages)
                if system == "macos":
                    self.assertEqual([c.args[0][1] for c in run.call_args_list], ["--force", "--verify"])
                name = f"{package.APP}-v0.1.0-beta.3-{system}-{arch}"
                self.assertEqual(result.name, name + (".tar.gz" if system == "linux" else ".zip"))
                digest = hashlib.sha256(result.read_bytes()).hexdigest()
                self.assertEqual(Path(str(result) + ".sha256").read_bytes(), f"{digest}  {result.name}\n".encode())
                if system == "linux":
                    with tarfile.open(result) as a:
                        files = {m.name: (a.extractfile(m).read(), m.mode) for m in a if m.isfile()}
                    self.assertIn(name + "/share/applications/modavd-rust-manager.desktop", files)
                    prefix, exe = name + "/", "bin/" + package.APP
                    docs = prefix + "share/doc/" + package.APP + "/"
                else:
                    with zipfile.ZipFile(result) as z:
                        files = {m.filename: (z.read(m), stat.S_IMODE(m.external_attr >> 16)) for m in z.infolist()}
                    prefix = ""
                    if system == "macos":
                        app = package.DISPLAY + ".app/Contents/"
                        plist = plistlib.loads(files[app + "Info.plist"][0])
                        self.assertEqual(plist["CFBundleExecutable"], package.APP)
                        self.assertEqual(plist["CFBundleShortVersionString"], "0.1.0")
                        exe, docs = app + "MacOS/" + package.APP, app + "Resources/"
                    else:
                        exe, docs = package.APP + ".exe", ""
                self.assertEqual(files[prefix + exe], (data, 0o755))
                self.assertEqual(files[prefix + "SHA256SUMS.txt"][0],
                                 f"{hashlib.sha256(data).hexdigest()}  {exe}\n".encode())
                self.assertIn(docs + "README.md", files)
                notices = docs + "THIRD-PARTY/"
                self.assertIn(notices + "DEPENDENCIES.tsv", files)
                self.assertIn(notices + "epaint_default_fonts-1/LICENSE-APACHE", files)
                self.assertIn(notices + "epaint_default_fonts-1/fonts/Hack-Regular.txt", files)
        self.assertEqual(len(list(self.out.iterdir())), 12)


if __name__ == "__main__":
    unittest.main()

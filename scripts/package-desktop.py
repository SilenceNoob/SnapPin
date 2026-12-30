#!/usr/bin/env python3
"""Build a portable Windows ZIP or a signed, universal macOS application."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
ASSETS = ROOT / "assets"
MIN_MACOS = "14.0"


def run(*args):
    subprocess.run(args, check=True, cwd=ROOT)


def build(target_dir, triple, suffix=""):
    run("cargo", "build", "--release", "--locked", "--bin", "snappin",
        "--target", triple)
    return target_dir / triple / "release" / ("snappin" + suffix)


def macos(stage, target_dir, version):
    os.environ["MACOSX_DEPLOYMENT_TARGET"] = MIN_MACOS
    lipo = shutil.which("lipo") or shutil.which("llvm-lipo")
    if not lipo:
        sys.exit("Packaging needs Xcode command line tools (lipo) or llvm-lipo.")
    slices = [build(target_dir, arch + "-apple-darwin") for arch in ("aarch64", "x86_64")]
    app = stage / "SnapPin.app"
    contents = app / "Contents"
    resources = contents / "Resources"
    binary = contents / "MacOS" / "snappin"
    resources.mkdir(parents=True)
    binary.parent.mkdir()
    run(lipo, "-create", *slices, "-output", binary)
    binary.chmod(0o755)
    shutil.copyfile(ASSETS / "snappin.icns", resources / "SnapPin.icns")
    shutil.copyfile(ASSETS / "FONT-LICENSE.txt", resources / "FONT-LICENSE.txt")
    info = {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleLocalizations": ["en", "zh-Hans"],
        "CFBundleDisplayName": "SnapPin",
        "CFBundleExecutable": binary.name,
        "CFBundleIconFile": "SnapPin.icns",
        "CFBundleIdentifier": "app.snappin.desktop",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": "SnapPin",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": MIN_MACOS,
        "LSUIElement": True,
        "NSHighResolutionCapable": True,
        "NSPrincipalClass": "NSApplication",
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    # Local ad-hoc signature only. Never use a developer identity implicitly.
    if sys.platform == "darwin":
        run("codesign", "--force", "--sign", "-", "--timestamp=none", app)
        run("codesign", "--verify", "--strict", app)
    else:
        run("rcodesign", "sign", app)
        # The cross-host verifier expects CMS data, absent for ad-hoc builds.
        # Inspect both directories here. macOS builds use Apple's full check.
        run("rcodesign", "print-signature-info", binary)
    run(lipo, binary, "-verify_arch", "x86_64", "arm64")
    return "macos-universal"


def windows(stage, target_dir, toolchain):
    exe = build(target_dir, "x86_64-pc-windows-" + toolchain, ".exe")
    shutil.copyfile(exe, stage / "SnapPin.exe")
    shutil.copyfile(ASSETS / "FONT-LICENSE.txt", stage / "FONT-LICENSE.txt")
    return "windows-x86_64"


def package(platform):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"], cwd=ROOT
    ))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "snappin")
    target_dir = Path(metadata["target_directory"])
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=DIST, prefix=".stage.") as temp:
        stage = Path(temp) / "package"
        stage.mkdir()
        if platform == "macos":
            suffix = macos(stage, target_dir, version)
        else:
            suffix = windows(stage, target_dir, "gnu" if platform == "windows-gnu" else "msvc")
        shutil.copyfile(ROOT / "docs" / "DESKTOP.md", stage / "README.md")
        archive = Path(temp) / f"SnapPin-{version}-{suffix}.zip"
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as output:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    output.write(path, path.relative_to(stage))
        with zipfile.ZipFile(archive) as output:
            if output.testzip() is not None:
                sys.exit("Archive integrity check failed.")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = archive.with_name(archive.name + ".sha256")
        checksum.write_bytes(f"{digest}  {archive.name}\n".encode("ascii"))
        for path in (archive, checksum):
            path.replace(DIST / path.name)
            print(f"dist/{path.name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=("windows", "windows-gnu", "macos"))
    package(parser.parse_args().platform)

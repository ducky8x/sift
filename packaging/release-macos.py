#!/usr/bin/env python3
"""Build a Sift app bundle and signed Sparkle assets; never publishes them."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tempfile
import urllib.request
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
RELEASES = "https://github.com/riye-prog/sift/releases"
FEED = f"{RELEASES}/latest/download/appcast.xml"
BUNDLE_ID = "local.sift.seedfinder"
MIN_MACOS = "12.0"
SPARKLE_VERSION = "2.11.1"
SPARKLE_FILE = f"Sparkle-{SPARKLE_VERSION}.tar.xz"
SPARKLE_SHA = "d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98"
SPARKLE_NS = "http://www.andymatuschak.org/xml-namespaces/sparkle"


def run(*args, capture=False):
    return subprocess.run(args, cwd=ROOT, check=True, text=True, capture_output=capture).stdout


def appcast(path, version, build, archive, signature):
    ET.register_namespace("sparkle", SPARKLE_NS)
    q = lambda name: f"{{{SPARKLE_NS}}}{name}"
    rss = ET.Element("rss", version="2.0")
    channel = ET.SubElement(rss, "channel")
    ET.SubElement(channel, "title").text = "Sift updates"
    ET.SubElement(channel, q("bundleIdentifier")).text = BUNDLE_ID
    item = ET.SubElement(channel, "item")
    ET.SubElement(item, "title").text = f"Sift {version}"
    ET.SubElement(item, q("version")).text = build
    ET.SubElement(item, q("shortVersionString")).text = version
    ET.SubElement(item, q("minimumSystemVersion")).text = MIN_MACOS
    ET.SubElement(item, "enclosure", {
        "url": f"{RELEASES}/download/v{version}/{archive.name}",
        "length": str(archive.stat().st_size),
        "type": "application/octet-stream",
        q("edSignature"): signature,
    })
    ET.indent(rss)
    ET.ElementTree(rss).write(path, encoding="utf-8", xml_declaration=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="new directory outside the checkout")
    parser.add_argument("--build", required=True, help="increasing CFBundleVersion (1.1.0 was build 2)")
    parser.add_argument("--public-key", required=True, help="Sparkle public Ed25519 key")
    parser.add_argument("--key-file", type=Path, help="optional Sparkle private key file outside the checkout; otherwise uses the sift Keychain account")
    parser.add_argument("--sparkle-archive", type=Path, help="reuse a copy of the pinned upstream tarball")
    parser.add_argument("--icon", type=Path, help="optional macOS .icns file")
    args = parser.parse_args()
    output = args.output.resolve()
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        parser.error("build Sift releases on an Apple Silicon Mac")
    if output == ROOT or ROOT in output.parents or output.exists():
        parser.error("--output must be a new directory outside this checkout")
    if args.key_file and ROOT in args.key_file.resolve().parents:
        parser.error("keep the private key outside the checkout")
    if not re.fullmatch(r"[1-9][0-9]{0,3}", args.build) or int(args.build) < 3:
        parser.error("--build must be an increasing integer from 3 to 9999")
    try:
        valid = len(base64.b64decode(args.public_key, validate=True)) == 32
    except ValueError:
        valid = False
    if not valid:
        parser.error("--public-key must be the base64-encoded Sparkle public key")

    metadata = json.loads(run("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1", capture=True))
    version = next(p["version"] for p in metadata["packages"] if p["manifest_path"] == str(ROOT / "Cargo.toml"))
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        parser.error("the appcast only ships stable major.minor.patch releases")
    signing = ["--ed-key-file", str(args.key_file.resolve())] if args.key_file else ["--account", "sift"]
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sift-macos-", dir=output.parent) as scratch:
        work = Path(scratch)
        tarball = work / SPARKLE_FILE
        if args.sparkle_archive:
            shutil.copyfile(args.sparkle_archive, tarball)
        else:
            url = f"https://github.com/sparkle-project/Sparkle/releases/download/{SPARKLE_VERSION}/{SPARKLE_FILE}"
            with urllib.request.urlopen(url, timeout=60) as response, tarball.open("wb") as local:
                shutil.copyfileobj(response, local)
        with tarball.open("rb") as file:
            if hashlib.file_digest(file, "sha256").hexdigest() != SPARKLE_SHA:
                raise SystemExit("Sparkle archive does not match the pinned SHA-256")
        sparkle = work / "sparkle"
        sparkle.mkdir()
        run("/usr/bin/tar", "-xJf", tarball, "-C", sparkle)
        run("/usr/bin/codesign", "--verify", "--deep", "--strict", sparkle / "Sparkle.framework")

        run("cargo", "build", "--locked", "--release", "--target", "aarch64-apple-darwin", "--bin", "sift")
        binary = Path(metadata["target_directory"]) / "aarch64-apple-darwin/release/sift"
        products = work / "products"
        bundle = products / "Sift.app"
        contents = bundle / "Contents"
        (contents / "MacOS").mkdir(parents=True)
        shutil.copy2(binary, contents / "MacOS/sift")
        framework = contents / "Frameworks/Sparkle.framework"
        framework.parent.mkdir()
        run("/usr/bin/ditto", sparkle / "Sparkle.framework", framework)

        config = {
            "CFBundleName": "Sift", "CFBundleDisplayName": "Sift", "CFBundleIdentifier": BUNDLE_ID,
            "CFBundleExecutable": "sift", "CFBundlePackageType": "APPL", "CFBundleShortVersionString": version,
            "CFBundleVersion": args.build, "LSMinimumSystemVersion": MIN_MACOS, "NSHighResolutionCapable": True,
            "LSApplicationCategoryType": "public.app-category.utilities", "SUFeedURL": FEED,
            "SUPublicEDKey": args.public_key, "SURequireSignedFeed": True, "SUVerifyUpdateBeforeExtraction": True,
            "SUEnableAutomaticChecks": True,
        }
        if args.icon:
            (contents / "Resources").mkdir()
            shutil.copyfile(args.icon, contents / "Resources/Sift.icns")
            config["CFBundleIconFile"] = "Sift"
        (contents / "Info.plist").write_bytes(plistlib.dumps(config))
        # Like the existing release, this app has no Developer ID. Preserve Sparkle's
        # upstream signature and use the Sparkle public key as the update trust root.
        run("/usr/bin/codesign", "--force", "--sign", "-", bundle)
        run("/usr/bin/codesign", "--verify", "--deep", "--strict", bundle)

        archive = products / f"sift-{version}-mac-apple-silicon.zip"
        run("/usr/bin/ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", bundle, archive)
        sign = sparkle / "bin/sign_update"
        signature = run(sign, *signing, "-p", archive, capture=True).strip()
        run("/usr/bin/swift", ROOT / "packaging/verify-update.swift", args.public_key, signature, archive)
        feed = products / "appcast.xml"
        appcast(feed, version, args.build, archive, signature)
        run(sign, *signing, feed)
        run(sign, *signing, "--verify", feed)
        if output.exists():
            raise SystemExit(f"{output} appeared during packaging; refusing to replace it")
        os.rename(products, output)
    print(f"Built {output}. Publish the zip and appcast.xml together on GitHub release v{version}.")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Verify and package the maintained CLI without publishing it."""

import hashlib
import json
import os
import platform
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
COMPILER_SOURCE = "db9e0d106540096830f2af7ec1cc1454439e68f3"


def main():
    dist = sys.argv[1]
    expected_platforms = {
        "linux-64": ("Linux", {"x86_64"}),
        "osx-arm64": ("Darwin", {"arm64"}),
        "win-64": ("Windows", {"AMD64", "x86_64"}),
    }
    system, machines = expected_platforms[dist]
    assert platform.system() == system and platform.machine() in machines
    source = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    assert source == os.environ["EXPECTED_SHA"]
    subprocess.run(["git", "diff", "--exit-code", "HEAD"], cwd=ROOT, check=True)
    filename = "vl-convert.exe" if dist == "win-64" else "vl-convert"
    binary = ROOT / "target/release" / filename
    spec = {
        "data": {"values": [{"x": "a", "v": 1}, {"x": "b", "v": 2}]},
        "mark": "rect",
        "encoding": {
            "x": {"field": "x", "type": "nominal"},
            "color": {"field": "v", "type": "quantitative"},
            "stroke": {"field": "v", "type": "quantitative"},
        },
    }
    with tempfile.TemporaryDirectory() as temp:
        formats = [("svg", None), ("png", b"\x89PNG\r\n\x1a\n"), ("pdf", b"%PDF-")]
        for ext, magic in formats:
            output = Path(temp) / f"chart.{ext}"
            subprocess.run(
                [str(binary), f"vl2{ext}", "--vl-version", "6.5.0", "-o", str(output)],
                input=json.dumps(spec),
                text=True,
                check=True,
            )
            data = output.read_bytes()
            if magic:
                assert data.startswith(magic), ext
            else:
                svg = ElementTree.fromstring(data)
                gradients = list(svg.iter("{http://www.w3.org/2000/svg}linearGradient"))
                assert len(gradients) == 1
                cells = [
                    n
                    for n in svg.iter()
                    if n.get("aria-roledescription") == "rect mark"
                ]
                assert len(cells) == 2
                assert all(
                    n.get("fill") and n.get("fill") == n.get("stroke") for n in cells
                )
                assert cells[0].get("fill") != cells[1].get("fill")
    metadata = {
        "source_commit": source,
        "compiler_source_commit": COMPILER_SOURCE,
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "platform": dist,
    }
    destination = ROOT / "artifacts" / f"vl-convert_{dist}.zip"
    destination.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(destination, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.write(binary, f"bin/{binary.name}")
        archive.write(ROOT / "LICENSE", "bin/LICENSE")
        for license_file in sorted(ROOT.glob("thirdparty_*")):
            archive.write(license_file, f"bin/{license_file.name}")
        archive.writestr("bin/aov-build.json", json.dumps(metadata, indent=2) + "\n")
    print(json.dumps(metadata, indent=2))
    print(f"{hashlib.sha256(destination.read_bytes()).hexdigest()}  {destination.name}")


if __name__ == "__main__":
    main()

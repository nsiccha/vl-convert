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
COMPILER_SOURCE = "96cacea8f2937d40b018c5b8b570fe5458f90764"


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
    region = {
        "width": 300,
        "height": 300,
        "padding": 0,
        "autosize": "none",
        "data": {"values": [{"x": 2, "y": 8}, {"x": 8, "y": 2}]},
        "mark": {"type": "point", "filled": True},
        "params": [{"name": "brush", "select": {"type": "region"}}],
        "encoding": {
            "x": {
                "field": "x",
                "type": "quantitative",
                "scale": {"domain": [0, 10]},
                "axis": None,
            },
            "y": {
                "field": "y",
                "type": "quantitative",
                "scale": {"domain": [0, 10]},
                "axis": None,
            },
            "color": {
                "condition": {"param": "brush", "empty": False, "value": "#ff0000"},
                "value": "#222222",
            },
        },
    }
    with tempfile.TemporaryDirectory() as temp:
        formats = [
            ("vg", None),
            ("svg", None),
            ("png", b"\x89PNG\r\n\x1a\n"),
            ("pdf", b"%PDF-"),
        ]
        for ext, magic in formats:
            output = Path(temp) / f"region.{ext}"
            subprocess.run(
                [str(binary), f"vl2{ext}", "--vl-version", "6.5.0", "-o", str(output)],
                input=json.dumps(region),
                text=True,
                check=True,
            )
            data = output.read_bytes()
            if magic:
                assert data.startswith(magic), ext
            elif ext == "vg":
                compiled = data.decode()
                for name in ("lassoAppend", "lassoPath", "intersectLasso"):
                    assert name in compiled, name
                assert any(d["name"] == "brush_store" for d in json.loads(data)["data"])
            else:
                svg = ElementTree.fromstring(data)
                paths = [n.get("d") for n in svg.iter() if n.get("d") is not None]
                assert all(d == "" or d[0] in "Mm" for d in paths), paths
                points = [
                    n for n in svg.iter() if n.get("aria-roledescription") == "point"
                ]
                # Vega's linear scale puts y = 8 at 300 * (1 - 0.8), which is
                # 59.999999999999986 in double precision: compare numbers.
                placed = [
                    [float(v) for v in n.get("transform")[len("translate(") : -1].split(",")]
                    for n in points
                ]
                wanted = [[60, 60], [240, 240]]
                assert len(placed) == len(wanted) and all(
                    abs(a - b) < 1e-9
                    for got, want in zip(placed, wanted)
                    for a, b in zip(got, want)
                ), placed
                assert all(n.get("fill") == "#222222" for n in points)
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

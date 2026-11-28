#!/usr/bin/env python3
"""Differential test: Python reference implementation vs the Rust port.

Runs every example SVG through both implementations using the exact settings
from ``testing/comparison_tests/basic_usage/test.py`` and compares the two
G-code programs line by line, allowing numeric differences within the
operational tolerance (``TOLERANCES["operation"]``).

Usage (from the repository root):

    python testing/comparison_tests/compare_python_vs_rust.py
    python testing/comparison_tests/compare_python_vs_rust.py --verbose
    python testing/comparison_tests/compare_python_vs_rust.py --keep

Exit code is 0 when every example matches, 1 otherwise.
"""

import argparse
import os
import subprocess
import sys

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
# Make the in-repo `svg_to_gcode` package importable without installing it.
if REPO_ROOT not in sys.path:
    sys.path.insert(0, REPO_ROOT)
EXAMPLES_DIR = os.path.join(REPO_ROOT, "testing", "examples")
OUTPUT_DIR = os.path.join(REPO_ROOT, "out")
RUST_BIN = os.path.join(REPO_ROOT, "target", "debug", "falcon-cli")

# Settings used by testing/comparison_tests/basic_usage/test.py
COMPARISON_SETTINGS = {
    "laser_power": 1,
    "movement_speed": 300,
    "maximum_laser_power": 255,
    "pass_depth": 2,
}
COMPARISON_PASSES = 5

def python_version_header() -> str:
    """The generator comment the Python reference emits as its first line."""
    from importlib.metadata import version

    return f"; SvgToGcode v{version('svg_to_gcode')}"


def discover_examples() -> list[str]:
    """Every SVG in ``testing/examples`` (sorted, without extension)."""
    return sorted(
        os.path.splitext(name)[0]
        for name in os.listdir(EXAMPLES_DIR)
        if name.lower().endswith(".svg")
    )


def python_gcode(svg_bytes: bytes) -> str:
    """Compile an SVG with the Python reference implementation."""
    from svg_to_gcode.compiler import Compiler, interfaces
    from svg_to_gcode.svg_parser import parse_string

    compiler = Compiler(interfaces.Gcode, params=dict(COMPARISON_SETTINGS))
    curves = parse_string(svg_bytes, transform_origin=True)
    compiler.append_curves(curves)
    return compiler.compile(passes=COMPARISON_PASSES)


def rust_gcode(svg_path: str) -> str:
    """Compile an SVG with the Rust CLI."""
    if not os.path.isfile(RUST_BIN):
        raise RuntimeError(
            f"Rust binary not found at {RUST_BIN}. Run `cargo build -p falcon-cli` first."
        )

    command = [
        RUST_BIN,
        svg_path,
        "--passes",
        str(COMPARISON_PASSES),
        "--movement-speed",
        str(COMPARISON_SETTINGS["movement_speed"]),
        "--maximum-laser-power",
        str(COMPARISON_SETTINGS["maximum_laser_power"]),
        "--laser-power",
        str(COMPARISON_SETTINGS["laser_power"]),
        "--pass-depth",
        str(COMPARISON_SETTINGS["pass_depth"]),
        # Align the generator comment with the Python reference.
        "--version-header",
        python_version_header(),
    ]
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise RuntimeError(f"falcon-cli failed: {result.stderr.strip()}")
    return result.stdout


def compare(python_code: str, rust_code: str, tolerance: float):
    """Compare two G-code programs.

    Returns a list of human-readable difference descriptions. An empty list
    means the programs are equivalent within the operational tolerance.
    """
    py_lines = python_code.splitlines()
    rs_lines = rust_code.splitlines()

    if len(py_lines) != len(rs_lines):
        return [
            f"line count differs: python={len(py_lines)} rust={len(rs_lines)}"
        ]

    differences = []
    for index, (py_line, rs_line) in enumerate(zip(py_lines, rs_lines), start=1):
        if py_line == rs_line:
            continue

        py_fragments = py_line.replace(";", "").split()
        rs_fragments = rs_line.replace(";", "").split()

        if len(py_fragments) != len(rs_fragments):
            differences.append(
                f"line {index}: token count differs\n"
                f"    python: {py_line!r}\n"
                f"    rust:   {rs_line!r}"
            )
            continue

        for py_fragment, rs_fragment in zip(py_fragments, rs_fragments):
            if py_fragment == rs_fragment:
                continue
            try:
                if abs(float(py_fragment) - float(rs_fragment)) > tolerance:
                    differences.append(
                        f"line {index}: value out of tolerance "
                        f"({py_fragment} vs {rs_fragment})\n"
                        f"    python: {py_line!r}\n"
                        f"    rust:   {rs_line!r}"
                    )
                    break
            except ValueError:
                differences.append(
                    f"line {index}: token differs "
                    f"({py_fragment!r} vs {rs_fragment!r})\n"
                    f"    python: {py_line!r}\n"
                    f"    rust:   {rs_line!r}"
                )
                break

    return differences


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verbose", action="store_true", help="print every difference")
    args = parser.parse_args()

    from svg_to_gcode import TOLERANCES

    tolerance = TOLERANCES["operation"]
    os.makedirs(OUTPUT_DIR, exist_ok=True)

    failures = 0
    for name in discover_examples():
        svg_path = os.path.join(EXAMPLES_DIR, f"{name}.svg")

        with open(svg_path, "rb") as svg_file:
            svg_bytes = svg_file.read()

        try:
            py_code = python_gcode(svg_bytes)
            rs_code = rust_gcode(svg_path)
        except Exception as error:  # noqa: BLE001 - report and continue
            print(f"ERROR {name}: {error}")
            failures += 1
            continue

        # Always write both outputs for inspection: out/<name>.<impl>.gcode
        with open(os.path.join(OUTPUT_DIR, f"{name}.python.gcode"), "w") as handle:
            handle.write(py_code)
        with open(os.path.join(OUTPUT_DIR, f"{name}.rust.gcode"), "w") as handle:
            handle.write(rs_code)

        differences = compare(py_code, rs_code, tolerance)
        if not differences:
            print(f"PASS  {name}")
            continue

        failures += 1
        print(f"FAIL  {name}: {len(differences)} differing line(s)")
        if args.verbose:
            for difference in differences:
                print(f"  - {difference}")
        else:
            for difference in differences[:5]:
                print(f"  - {difference.splitlines()[0]}")
            if len(differences) > 5:
                print(f"  ... {len(differences) - 5} more (use --verbose)")

    print()
    if failures:
        print(f"{failures} example(s) differ")
        return 1

    print("All examples match within operational tolerance")
    return 0


if __name__ == "__main__":
    sys.exit(main())

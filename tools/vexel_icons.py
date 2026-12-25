#!/usr/bin/env python3
"""Build an icon font pack and run a Vexel application with it in Kitty."""

import argparse
import filecmp
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path


def read_pack(data):
    if not isinstance(data, dict):
        raise ValueError("expected a pack manifest")
    pack, icons = data.get("pack"), data.get("icons")
    if not isinstance(pack, dict) or not isinstance(icons, dict) or not icons:
        raise ValueError("expected [pack] and at least one [icons.NAME] entry")
    pack_id = pack.get("id", "")
    family = pack.get("family", "")
    if not isinstance(pack_id, str) or not re.fullmatch(r"[a-z][a-z0-9-]{0,47}", pack_id):
        raise ValueError("pack.id must be a lowercase identifier")
    if not isinstance(family, str) or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ._-]{0,79}", family):
        raise ValueError("pack.family must be an ASCII font family name")

    claimed = set()
    normalized = {}
    for name, icon in sorted(icons.items()):
        if not re.fullmatch(r"[a-z][a-z0-9_-]{0,63}", name) or not isinstance(icon, dict):
            raise ValueError(f"invalid icon entry {name!r}")
        codepoint = icon.get("codepoint", "")
        fallback = icon.get("fallback", "")
        if not isinstance(codepoint, str) or not re.fullmatch(r"U\+[0-9A-Fa-f]{4,6}", codepoint):
            raise ValueError(f"{name}: expected a code point such as U+E100")
        number = int(codepoint[2:], 16)
        if not (0xE000 <= number <= 0xF8FF or 0xF0000 <= number <= 0xFFFFD
                or 0x100000 <= number <= 0x10FFFD):
            raise ValueError(f"{name}: use a Unicode private-use code point")
        if number in claimed:
            raise ValueError(f"{name}: duplicate code point U+{number:X}")
        if not isinstance(fallback, str) or not re.fullmatch(r"[ -~]+", fallback) or not fallback.strip():
            raise ValueError(f"{name}: fallback must contain printable ASCII text")
        claimed.add(number)
        normalized[name] = {**icon, "codepoint": f"U+{number:X}"}
    return pack, normalized


def font_path(pack_dir, pack):
    filename = pack.get("font")
    if filename not in ("font.ttf", "font.otf"):
        raise ValueError(f"{pack_dir}: invalid bundled font filename")
    return pack_dir / filename


def verify_font(font, pack, icons):
    output = subprocess.check_output(
        ["fc-scan", "--format", "%{family}\t%{charset}\n", str(font)], text=True
    ).splitlines()
    if len(output) != 1:
        raise ValueError(f"{font}: expected a single font face")
    families, charset = output[0].split("\t", 1)
    if pack["family"] not in families.split(","):
        raise ValueError(f"{font}: expected family {pack['family']!r}, found {families!r}")
    ranges = []
    for part in charset.split():
        bounds = part.split("-")
        ranges.append((int(bounds[0], 16), int(bounds[-1], 16)))
    for name, icon in icons.items():
        number = int(icon["codepoint"][2:], 16)
        if not any(first <= number <= last for first, last in ranges):
            raise ValueError(f"{font}: missing {icon['codepoint']} for icon {name}")


def prepare_svg(source, destination):
    root = ET.parse(source).getroot()
    namespace = "{http://www.w3.org/2000/svg}"
    if root.tag != namespace + "svg":
        raise ValueError(f"{source}: expected an SVG with the SVG namespace")
    supported = {"svg", "g", "path", "rect", "circle", "ellipse", "line",
                 "polygon", "polyline", "title", "desc"}
    for node in root.iter():
        if not node.tag.startswith(namespace) or node.tag.removeprefix(namespace) not in supported:
            raise ValueError(f"{source}: convert {node.tag.rsplit('}', 1)[-1]} to SVG paths")
        for key, value in node.attrib.items():
            if key.rsplit("}", 1)[-1] in {"href", "src"} or re.search(r"url\s*\(", value, re.I):
                raise ValueError(f"{source}: external references and paint servers are unsupported")
            if "currentColor" in value:
                node.set(key, value.replace("currentColor", "#000000"))
    ET.register_namespace("", namespace[1:-1])
    ET.ElementTree(root).write(destination, encoding="utf-8", xml_declaration=True)


def compile_font(specification):
    import fontforge

    font = fontforge.font()
    font.encoding = "UnicodeFull"
    font.familyname = specification["family"]
    font.fullname = specification["family"]
    font.fontname = "VexelIcon-" + specification["id"]
    font.ascent = 800
    font.descent = 200
    for name, icon in specification["icons"].items():
        glyph = font.createChar(int(icon["codepoint"][2:], 16), name)
        glyph.importOutlines(icon["svg"])
        left, bottom, right, top = glyph.boundingBox()
        if right <= left or top <= bottom:
            raise ValueError(f"{name}: SVG has no usable outlines")
        scale = 740 / max(right - left, top - bottom)
        x = 500 - (left + right) * scale / 2
        y = 300 - (bottom + top) * scale / 2
        glyph.transform((scale, 0, 0, scale, x, y))
        glyph.correctDirection()
        glyph.round()
        glyph.width = 1000
    font.generate(specification["output"])


def rust_catalog(pack_id, icons):
    lines = [
        "// Generated by tools/vexel_icons.py.",
        "use vexel::icons::{Icon, IconPack};",
        "",
        "pub const ICONS: IconPack = IconPack::new(",
        f"    {json.dumps(pack_id)},",
        "    &[",
    ]
    for name, icon in icons.items():
        number = icon["codepoint"][2:].lower()
        fallback = json.dumps(icon["fallback"])
        lines.append(f'        Icon::new("{name}", "\\u{{{number}}}", {fallback}),')
    lines.extend(("    ],", ");", ""))
    return "\n".join(lines)


def build_pack(manifest, output):
    with manifest.open("rb") as source:
        pack, icons = read_pack(tomllib.load(source))
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".vexel-icons-", dir=output.parent) as staging:
        stage = Path(staging)
        if "font" in pack:
            font_source = pack["font"]
            if not isinstance(font_source, str) or Path(font_source).suffix.lower() not in {".ttf", ".otf"}:
                raise ValueError("pack.font must point to a .ttf or .otf file")
            if any("svg" in icon for icon in icons.values()):
                raise ValueError("a pack with an existing font cannot also declare SVG sources")
            font = stage / ("font" + Path(font_source).suffix.lower())
            shutil.copyfile(manifest.parent / font_source, font)
        else:
            font = stage / "font.ttf"
            outlines = {}
            for name, icon in icons.items():
                svg = icon.get("svg")
                if not isinstance(svg, str) or Path(svg).suffix.lower() != ".svg":
                    raise ValueError(f"{name}: expected a path to an SVG file")
                outline = stage / f"{name}.svg"
                prepare_svg(manifest.parent / svg, outline)
                outlines[name] = {**icon, "svg": str(outline)}
            spec = stage / "compile.json"
            spec.write_text(json.dumps({**pack, "icons": outlines, "output": str(font)}), encoding="utf-8")
            subprocess.run(
                ["fontforge", "-lang=py", "-script", str(Path(__file__).resolve()), "_compile", str(spec)],
                check=True,
            )
        verify_font(font, pack, icons)
        catalog = stage / "catalog.rs"
        catalog.write_text(rust_catalog(pack["id"], icons), encoding="utf-8")
        bundle = stage / "pack.json"
        bundle.write_text(json.dumps({
            "pack": {"id": pack["id"], "family": pack["family"], "font": font.name},
            "icons": {name: {key: icon[key] for key in ("codepoint", "fallback")}
                      for name, icon in icons.items()},
        }, indent=2) + "\n", encoding="utf-8")
        output.mkdir(exist_ok=True)
        for artifact in (font, catalog, bundle):
            artifact.replace(output / artifact.name)


def write_fontconfig(config, directory, base):
    root = ET.Element("fontconfig")
    ET.SubElement(root, "include").text = base
    ET.SubElement(root, "dir").text = str(directory)
    ET.SubElement(root, "cachedir").text = str(config.parent / "cache")
    ET.ElementTree(root).write(config, encoding="utf-8", xml_declaration=True)


def run_app(packs, command):
    if not command:
        raise ValueError("provide the application command after --")
    with tempfile.TemporaryDirectory(prefix="vexel-icons-") as temporary:
        workspace = Path(temporary)
        fonts = workspace / "fonts"
        fonts.mkdir()
        ids = set()
        families = set()
        claimed = {}
        mappings = []
        font_files = []
        for pack_dir in packs:
            pack, icons = read_pack(json.loads((pack_dir / "pack.json").read_text(encoding="utf-8")))
            pack_id, family = pack["id"], pack["family"]
            if pack_id in ids or family.lower() in families:
                raise ValueError(f"duplicate pack id or font family in {pack_dir}")
            codes = []
            for icon in icons.values():
                codepoint = icon["codepoint"]
                if codepoint in claimed:
                    raise ValueError(f"{codepoint} is used by both {claimed[codepoint]} and {pack_id}")
                claimed[codepoint] = pack_id
                codes.append(codepoint)
            ids.add(pack_id)
            families.add(family.lower())
            font = font_path(pack_dir, pack)
            staged_font = fonts / (pack_id + font.suffix)
            shutil.copyfile(font, staged_font)
            verify_font(staged_font, pack, icons)
            mapping = ",".join(codes)
            mappings.extend(("-o", f"symbol_map={mapping} {family}", "-o", f"narrow_symbols={mapping} 1"))
            font_files.append((family, staged_font))

        config = workspace / "fonts.conf"
        write_fontconfig(config, fonts, os.environ.get("FONTCONFIG_FILE", "/etc/fonts/fonts.conf"))
        env = {**os.environ, "FONTCONFIG_FILE": str(config)}
        for family, bundled in font_files:
            pattern = family.replace("-", r"\-")
            selected = subprocess.check_output(
                ["fc-match", "--format", "%{file}", pattern], env=env, text=True
            )
            if not selected or not filecmp.cmp(bundled, selected, shallow=False):
                raise ValueError(f"Fontconfig selected a different file for {family!r}; use a unique family")
        active_packs = ",".join(sorted(ids))
        return subprocess.run([
            "kitty", "--single-instance=no", "--session", "none", *mappings, "--",
            "env", f"VEXEL_ICON_PACKS={active_packs}", *command,
        ], env=env).returncode


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    subcommands = parser.add_subparsers(dest="action", required=True)
    build = subcommands.add_parser("build", help="build or package a font")
    build.add_argument("manifest", type=Path)
    build.add_argument("--out", type=Path, required=True)
    run = subcommands.add_parser("run", help="run an application in a new Kitty instance")
    source = run.add_mutually_exclusive_group(required=True)
    source.add_argument("--pack", type=Path, action="append", help="path to a built pack")
    source.add_argument("--manifest", type=Path, action="append", help="build this icons.toml before launch")
    run.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    if args.action == "build":
        build_pack(args.manifest, args.out)
        return 0
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if args.pack:
        return run_app(args.pack, command)
    if not command:
        run.error("provide the application command after --")
    with tempfile.TemporaryDirectory(prefix="vexel-icon-build-") as temporary:
        packs = []
        for index, manifest in enumerate(args.manifest):
            pack = Path(temporary) / str(index)
            build_pack(manifest, pack)
            packs.append(pack)
        return run_app(packs, command)


if __name__ == "__main__":
    try:
        if sys.argv[1:2] == ["_compile"]:
            compile_font(json.loads(Path(sys.argv[2]).read_text(encoding="utf-8")))
        else:
            sys.exit(main(sys.argv[1:]))
    except (ValueError, OSError, ET.ParseError, subprocess.CalledProcessError) as error:
        sys.exit(f"vexel-icons: {error}")

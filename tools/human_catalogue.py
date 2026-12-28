#!/usr/bin/env python3
"""Build local front/profile references with Exarust and Pillow. No asset export."""

import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def examples(body):
    base = {
        "height": 0.5,
        "fullness": 0.45,
        "muscle": 0.5,
        "age": 0.25,
        "skin": (0.5, 0.5),
        "hair": 9,
        "wavy": 0,
        "colour": (40, 60, 25),
        "beard": 0,
        "face": (0.5,) * 6,
    }
    rows = []

    def add(section, title, **changes):
        p = dict(base, **changes)
        fields = [
            "v1",
            body,
            p["height"],
            p["fullness"],
            p["muscle"],
            p["age"],
            *p["skin"],
            p["hair"],
            p["wavy"],
            *p["colour"],
            p["beard"],
            *p["face"],
        ]
        rows.append(
            dict(
                id=f"{body}{len(rows) + 1:03}",
                section=section,
                label=title,
                views={
                    "Idade": ["base", "retrato"],
                    "Proporções": ["base"],
                    "Pele": ["corpo", "retrato"],
                }.get(section, ["retrato"]),
                profile=" ".join(map(str, fields)),
                body=body,
                **p,
            )
        )

    ages = (
        ["Adulto jovem", "Adulto", "Meia-idade", "Maduro", "Idoso"]
        if body == "M"
        else ["Adulta jovem", "Adulta", "Meia-idade", "Madura", "Idosa"]
    )
    for i, label in enumerate(ages):
        add(
            "Idade",
            f"{label}   ·   {i * 25}%",
            age=i / 4,
            colour=(40, 55 + i * 37, 28 + i * 54),
        )
    for axis in ("fullness", "muscle", "height"):
        for value in (0, 0.5, 1):
            dims = {"height": 0.5, "fullness": 0.5, "muscle": 0.5, axis: value}
            h, f, m = dims.values()
            add(
                "Proporções",
                f"A {h * 100:.0f}   G {f * 100:.0f}   M {m * 100:.0f}",
                hair=0,
                **dims,
            )
    for u in (0, 0.5, 1):
        for v in (0, 0.5, 1):
            add("Pele", f"Tom   {u:g} / {v:g}", skin=(u, v))
    add("Cabelo", "Sem cabelo", hair=0)
    colours = [
        ("Preto quente", (0, 0, 0)),
        ("Castanho", (12, 45, 15)),
        ("Loiro", (85, 235, 18)),
        ("Ruivo", (165, 165, 0)),
        ("Grisalho", (90, 145, 210)),
        ("Branco", (55, 240, 255)),
    ]
    for i in range(1, 13):
        w = (i - 1) % 2
        add(
            "Cabelo",
            f"{i:02}   ·   {'Ondulado' if w else 'Liso'}",
            hair=i,
            wavy=w,
            colour=(65, 110, 30),
        )
    add("Cabelo", "02   ·   Liso", hair=2, colour=(65, 110, 30))
    for label, values in colours:
        add("Cor do cabelo", label, hair=2, colour=values)
    if body == "M":
        for i in range(7):
            add("Barba", f"Barba   {i:02}" if i else "Sem barba", beard=i, hair=10)
    add("Feições", "Rosto A", face=(0.1, 0.85, 0.2, 0.75, 0.8, 0.15))
    add("Feições", "Neutro")
    add("Feições", "Rosto B", face=(0.9, 0.15, 0.8, 0.25, 0.2, 0.85))
    for label, values in [
        ("Preto frio", (0, 0, 255)),
        ("Café", (12, 9, 55)),
        ("Castanho escuro", (34, 22, 0)),
        ("Mogno", (165, 62, 0)),
        ("Castanho dourado", (80, 89, 2)),
        ("Castanho acinzentado", (0, 40, 125)),
    ]:
        add("Cor do cabelo", label, hair=2, colour=values)
    return rows


def render(binary, work, profiles, folder):
    count = len(profiles)
    width, height = (800, 424) if folder == "retrato" else (560, 600)
    source = work / "input.txt"
    source.write_text("".join(r["profile"] + "\n" for r in profiles))
    image = work / "strip.png"
    image.unlink(missing_ok=True)
    command = [
        str(binary),
        "character",
        {
            "retrato": "--portrait-sheet",
            "corpo": "--human-sheet",
            "base": "--base-sheet",
        }[folder],
        str(source),
        "--no-settings",
        "--no-fps",
        "--fixed-frames",
        "--no-shadows",
        "--no-gi",
        "--no-supersample",
        "--size",
        f"{count * width}x{height}",
        "--frames",
        "5",
        "--screenshot",
        str(image),
        "--offscreen",
        str(work / "frame"),
    ]
    with (
        (work / "run.log").open("w+") as log,
        subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT
        ) as proc,
    ):
        try:
            code = proc.wait(timeout=300)
        except subprocess.TimeoutExpired:
            proc.kill()
            raise
        log.seek(0)
        text = log.read()
        if code or " ERROR " in text or not image.exists():
            raise RuntimeError(
                f"{profiles[0]['id']}: render failed ({code})\n{text[-3000:]}"
            )
    with Image.open(image) as result:
        if result.size != (count * width, height):
            raise ValueError(f"Unexpected image dimensions: {result.size}")
        for i in range(count):
            pair = result.crop((i * width, 0, (i + 1) * width, height)).convert("RGB")
            if max(b - a for a, b in pair.getextrema()) < 20:
                raise ValueError(f"Blank pair: {profiles[i]['id']}")
            yield pair


def page(rows, directory, portrait, title, path, font_path, columns=3):
    w, h = (800, 424) if portrait else (560, 600)
    cols = min(columns, len(rows))
    pad = 12
    stride = h + 66
    image = Image.new(
        "RGB",
        (pad + cols * (w + pad), 110 + stride * ((len(rows) + cols - 1) // cols)),
        "#111921",
    )
    d = ImageDraw.Draw(image)
    font = lambda size: ImageFont.truetype(font_path, size)
    d.text((26, 13), title, font=font(31), fill="#f4ead6")
    caption = {
        "Proporções": "A: altura    G: gordura    M: musculatura    /    Uma variável por linha, de 0 a 100",
        "Pele": "Coordenadas da paleta de pele    /    Mesma luz e constituição",
        "Idade": "Do adulto jovem à velhice    /    "
        + (
            "Cabelo gradualmente grisalho"
            if portrait
            else "Mesma constituição e altura"
        ),
        "Cor do cabelo": "Mesmo penteado e iluminação    /    Os valores de cada cor estão nos parâmetros do perfil",
    }.get(
        rows[0]["section"], "Frente e perfil    /    Mesmo enquadramento e iluminação"
    )
    d.text((27, 60), caption, font=font(18), fill="#9aafbe")
    small, label = font(17), font(22)
    for i, r in enumerate(rows):
        x, y = pad + (i % cols) * (w + pad), 104 + (i // cols) * stride
        with Image.open(directory / (r["id"] + ".png")) as im:
            image.paste(im, (x, y))
        d.text((x + 10, y + h + 11), r["id"], font=label, fill="#6cceb9")
        d.text((x + 88, y + h + 11), r["label"], font=label, fill="#f4ead6")
        d.text(
            (x + w - 104, y + h + 17),
            "FRENTE   /   90°",
            font=small,
            anchor="mt",
            fill="#9aafbe",
        )
    image.save(path)


def index(root, groups):
    # Embed the data to allow opening directly from a file manager.
    rows = [r for _, group in groups for r in group]
    template = Path(__file__).with_name("human_catalogue.html").read_text()
    payload = json.dumps(rows, ensure_ascii=False).replace("<", r"\u003c")
    (root / "index.html").write_text(template.replace("/*PROFILES*/[]", payload))


def build_groups(rows):
    groups = []
    for sex, title in [("M", "Homem"), ("F", "Mulher")]:
        subset = [r for r in rows if r["body"] == sex]
        for section in dict.fromkeys(r["section"] for r in subset):
            items = [r for r in subset if r["section"] == section]
            if section == "Cor do cabelo":
                items = [items[0], *items[6:], *items[1:6]]
            groups.append(
                (
                    title + "  /  " + section,
                    items,
                )
            )
    return groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/debug/exarust"))
    parser.add_argument("--font", default=None)
    parser.add_argument(
        "--resume",
        action="store_true",
        help="Reuse complete pairs from this same build and list",
    )
    args = parser.parse_args()
    if not args.font:
        args.font = (
            subprocess.check_output(["fc-match", "-f", "%{file}", "sans"], text=True)
            if shutil.which("fc-match")
            else "DejaVuSans.ttf"
        )
    ImageFont.truetype(args.font, 18)
    root = args.output.resolve()
    root.mkdir(exist_ok=True, parents=True)
    groups = build_groups(examples("M") + examples("F"))
    rows = [r for _, group in groups for r in group]
    (root / "perfis.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2))
    (root / "perfis.txt").write_text("".join(r["profile"] + "\n" for r in rows))
    with tempfile.TemporaryDirectory(dir=root) as work:
        for folder in ("base", "retrato", "corpo"):
            dest = root / folder
            dest.mkdir(exist_ok=True)
            todo = []
            references = {}
            for r in rows:
                if folder not in r["views"] or r["profile"] in references:
                    continue
                references[r["profile"]] = dest / (r["id"] + ".png")
                if not args.resume or not references[r["profile"]].exists():
                    todo.append(r)
            for start in range(0, len(todo), 8):
                batch = todo[start : start + 8]
                print(folder, batch[0]["id"], batch[-1]["id"], flush=True)
                for r, im in zip(
                    batch,
                    render(args.binary.resolve(), Path(work), batch, folder),
                    strict=True,
                ):
                    im.save(dest / (r["id"] + ".png"))
            for i, (title, group) in enumerate(groups):
                if folder not in group[0]["views"]:
                    continue
                for r in group:
                    src = references[r["profile"]]
                    dst = dest / (r["id"] + ".png")
                    if src != dst:
                        shutil.copyfile(src, dst)
                page(
                    group,
                    dest,
                    folder == "retrato",
                    title + ("  /  Malha base" if folder == "base" else ""),
                    root / f"{i + 1:02}-{group[0]['body']}-{folder}.png",
                    args.font,
                )
    index(root, groups)
    print(len(rows), "examples,", sum(len(r["views"]) * 2 for r in rows), "views")


if __name__ == "__main__":
    main()

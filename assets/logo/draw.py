"""Draws the logos and icons as SVG files: python3 assets/logo/draw.py. Needs fontTools.

The numbers come from the source file of the Text Chat logo, a picture of 640 x 360 pixels.
"""
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ASSETS = Path(__file__).resolve().parent.parent
FONT = TTFont(ASSETS / "font/FontdinerSwanky-Regular.ttf")
GLYPHS, NAMES = FONT.getGlyphSet(), FONT.getBestCmap()
KERNING = FONT["kern"].kernTables[0].kernTable
EM = FONT["head"].unitsPerEm

GREEN, PINK = "#1DAE85", "#D635D8"
DEV = "#FFB02E"
OUTLINE = 5.915
# Matrices a b c d e f of a text with a size of one pixel, as in the SVG function `matrix`.
TEXT = (142.199, -4.625, 27.953, 175.864, 96.866, 155.982)
TEXT_SHADOW = (142.439, -4.581, 28.638, 187.948, 109.16, 166.772)
CHAT = (142.043, -4.587, 27.193, 174.901, 98.548, 308.803)
CHAT_SHADOW = (144.253, -4.669, 29.706, 186.251, 110.835, 317.771)
FLAG = (0.88377, -0.46793, 0.46793, 0.88377, -245.846, 125.07)
STRIPES = ("#E22016", "#F28917", "#EFE524", "#78B82A", "#2C58A4", "#6D2380")
CHEVRONS = ((547, "#000"), (486.5, "#945516"), (426.5, "#7BCCE5"), (366, "#F4AEC8"), (306, "#FFF"), (246, "#FDD817"))


def mean(*rows):
    return [sum(column) / len(rows) for column in zip(*rows)]


LETTERS = mean(TEXT, CHAT)[:4]
SHADOW = mean(TEXT_SHADOW, CHAT_SHADOW)[:4]
SHADOW_OFFSET = mean(*([s - t for s, t in zip(shadow[4:], text[4:])]
                       for text, shadow in ((TEXT, TEXT_SHADOW), (CHAT, CHAT_SHADOW))))


def positions(text):
    x = 0
    for before, letter in zip(" " + text, text):
        glyph = NAMES[ord(letter)]
        x += KERNING.get((NAMES[ord(before)], glyph), 0)
        yield glyph, x
        x += GLYPHS[glyph].width


def outlines(text, matrix):
    """One path per letter."""
    a, b, c, d, e, f = matrix
    paths = []
    for glyph, x in positions(text):
        pen = SVGPathPen(GLYPHS, ntos=lambda value: f"{value:.2f}".rstrip("0").rstrip("."))
        GLYPHS[glyph].draw(TransformPen(pen, (a / EM, b / EM, -c / EM, -d / EM, e + a * x / EM, f + b * x / EM)))
        paths.append(pen.getCommands())
    return paths


def center(text):
    """The middle of the ink for a size of one pixel, with y downwards, and its extent."""
    boxes = []
    for glyph, x in positions(text):
        pen = BoundsPen(GLYPHS)
        GLYPHS[glyph].draw(pen)
        left, bottom, right, top = pen.bounds
        boxes.append((left + x, bottom, right + x, top))
    left, bottom, right, top = min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes)
    return (left + right) / 2 / EM, -(bottom + top) / 2 / EM, (right - left) / EM, (top - bottom) / EM


def paths(items, **attributes):
    return "".join("<path " + " ".join(f'{key.replace("_", "-")}="{value}"' for key, value in attributes.items())
                   + f' d="{item}"/>' for item in items).replace("<path  d", "<path d")


def lettering(text, matrix, shadow_matrix, colors, outline, shadow_edge, fill="#FFF"):
    letters = outlines(text, matrix)
    shadows = "".join(paths([item], fill=color, stroke=color) for item, color in zip(outlines(text, shadow_matrix), colors))
    return (f'<g stroke-linejoin="round"><g stroke-width="{shadow_edge:.3g}">{shadows}</g>'
            f'<g stroke="#000" stroke-width="{2 * outline:.4g}">{paths(letters)}</g><g fill="{fill}">{paths(letters)}</g></g>')


def word(text, size, x, y, colors, stretch=1, bold=1, fill="#FFF"):
    """`size` is relative to the original logo and `stretch` makes the letters taller."""
    middle_x, middle_y, _, _ = center(text)
    a, b, c, d = (value * size * factor for value, factor in zip(LETTERS, (1, 1, 1, stretch)))
    e, f = x - a * middle_x - c * middle_y, y - b * middle_x - d * middle_y
    shadow = [value * size * factor for value, factor in zip(SHADOW, (1, 1, 1, stretch))]
    offset = e + SHADOW_OFFSET[0] * size, f + SHADOW_OFFSET[1] * size * stretch
    return lettering(text, (a, b, c, d, e, f), (*shadow, *offset), colors, OUTLINE * size * bold, 2 * size, fill)


def flag(scale=1, x=0, y=0):
    """The flag has 983.5 x 625 units."""
    matrix = [value * scale for value in FLAG]
    matrix[4] += x
    matrix[5] += y
    parts = [f'<path d="M0 {i * 104.17:.4g}H983.5V{625 if i == 5 else (i + 1) * 104.17 + 1:.4g}H0Z" fill="{color}"/>'
             for i, color in enumerate(STRIPES)]
    for tip, color in CHEVRONS:
        edge = tip - 288.5
        corner = -edge / 288.5 * 312.5
        shape = (f"M0 0H{edge:g}L{tip:g} 312.5L{edge:g} 625H0Z" if edge > 0
                 else f"M0 {corner:.5g}L{tip:g} 312.5L0 {625 - corner:.5g}Z")
        parts.append(f'<path d="{shape}" fill="{color}"/>')
    parts.append('<circle cx="91" cy="312.5" r="65.3" fill="none" stroke="#66338B" stroke-width="15.5"/>')
    return f'<g transform="matrix({" ".join(f"{value:.5g}" for value in matrix)})">{"".join(parts)}</g>'


def gradient(name, line, color, stops):
    x1, y1, x2, y2 = line
    return (f'<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="{x1:g}" y1="{y1:g}" x2="{x2:g}" y2="{y2:g}">'
            + "".join(f'<stop offset="{at:.3g}" stop-color="{color}" stop-opacity="{alpha / 255:.3g}"/>' for at, alpha in stops)
            + "</linearGradient>")


def gradients(width, height):
    x, y = width / 640, height / 360
    return (gradient("light", (0, 0, 111 * x, 68 * y), "#FFD264", ((0, 222), (.45, 125), (.9, 30), (1, 0)))
            + gradient("dark", (197 * x, 184 * y, 518 * x, 483 * y), "#A56431",
                       ((0, 0), (.2, 36), (.46, 102), (.6, 142), (.725, 182), (1, 233))))


def save(path, label, width, height, defs, content):
    (ASSETS / path).write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" role="img" aria-label="{label}">\n'
        f"<defs>{defs}</defs>\n" + "\n".join(content) + "\n</svg>\n")


def logo(name, label, width, height, flag_place, words):
    right, bottom = width - 12, height - 9
    line = f"M13 12H{right}V{bottom}H13Z"
    frame = f'<path d="M0 0H{width}V{height}H0ZM13 12V{bottom + 1}H{right + 1}V12Z" fill="#0A0A0A" fill-opacity=".691"/>' + "".join(
        f'<path d="{line}" fill="none" stroke="{color}" stroke-width="9.28" stroke-linejoin="round"/>'
        for color in ("#EFAD3C", "url(#dark)", "url(#light)"))
    clip = f'<clipPath id="all"><path d="M0 0H{width}V{height}H0Z"/></clipPath>'
    save(f"logo/{name}.svg", label, width, height, gradients(width, height) + clip,
         [f'<g clip-path="url(#all)">{flag(*flag_place)}</g>', *words, frame])


def wide_flag(scale, tip_x, tip_y):
    """The flag without edges. The tip of the outer chevron is at the given place."""
    a, b, c, d = (value * scale for value in FLAG[:4])
    tip = CHEVRONS[0][0]
    matrix = a, b, c, d, tip_x - a * tip - c * 312.5, tip_y - b * tip - d * 312.5
    reach = 2500
    parts = [f'<path d="M{-reach} {i * 104.17 if i else -reach:.4g}H{reach}V{reach}H{-reach}Z" fill="{color}"/>' for i, color in enumerate(STRIPES)]
    parts += [f'<path d="M{tip - reach:g} {312.5 - reach * 312.5 / 288.5:.5g}L{tip:g} 312.5L{tip - reach:g} {312.5 + reach * 312.5 / 288.5:.5g}Z" fill="{color}"/>'
              for tip, color in CHEVRONS]
    parts.append('<circle cx="91" cy="312.5" r="65.3" fill="none" stroke="#66338B" stroke-width="15.5"/>')
    return f'<g transform="matrix({" ".join(f"{value:.5g}" for value in matrix)})">{"".join(parts)}</g>'


def nexus_banner(name, label, words, size, middle):
    """The header of a Nexus Mods page shows a strip of 168 pixels. Its texts cover the left side and its buttons the bottom."""
    left, right, gap = 610, 1280, 40 * size
    widths = [center(text)[2] * LETTERS[0] * size + SHADOW_OFFSET[0] * size for text, _ in words]
    x = (left + right - sum(widths) - gap * (len(words) - 1)) / 2
    letters = []
    for (text, color), width in zip(words, widths):
        slope = LETTERS[1] / LETTERS[0] * (x + width / 2 - (left + right) / 2)
        letters.append(word(text, size, x + width / 2 - SHADOW_OFFSET[0] * size / 2, middle + slope, [color] * len(text)))
        x += width + gap
    shade = gradient("shade", (0, 0, 760, 0), "#000", ((0, 205), (.6, 180), (.8, 90), (1, 0)))
    clip = '<clipPath id="all"><path d="M0 0H1300V372H0Z"/></clipPath>'
    save(f"logo/{name}.svg", label, 1300, 372, shade + clip,
         [f'<g clip-path="url(#all)">{wide_flag(.74, 760, middle + 50)}</g><path d="M0 0H760V372H0Z" fill="url(#shade)"/>', *letters])


def icon(name, flag_place, content, thickness, radius, small=False):
    inset = thickness / 2 + 4
    size = 512 - 2 * inset
    shape = f'x="{inset:g}" y="{inset:g}" width="{size:g}" height="{size:g}" rx="{radius}"'
    lines = [("#EFAD3C", thickness)] if small else [
        ("#0A0A0A", thickness + 8), ("#EFAD3C", thickness), ("url(#dark)", thickness), ("url(#light)", thickness)]
    frame = "".join(f'<rect {shape} fill="none" stroke="{color}" stroke-width="{width}"/>' for color, width in lines)
    defs = ("" if small else gradients(512, 512)) + f'<clipPath id="inside"><rect {shape}/></clipPath>'
    label = "Text Chat Overlay Dev" if "-dev" in name else "Text Chat Overlay"
    save(f"icon/{name}.svg", label, 512, 512, defs, [f'<g clip-path="url(#inside)">{flag(*flag_place)}</g>', frame, *content])


def small_letters(color):
    """Each letter has its own outline and a gap, so that the letters stay apart at 16 pixels."""
    left, gap, height, edge = 53, 16, 316, 28
    sizes = {letter: center(letter) for letter in "TCO"}
    a = (512 - 2 * left - 2 * gap) / sum(size[2] for size in sizes.values())
    c = LETTERS[2] * 1.75 * .6 * .35
    x, shapes = left, []
    for letter, (middle_x, middle_y, wide, high) in sizes.items():
        d = height / high
        shapes += outlines(letter, (a, 0, c, d, x + wide * a / 2 - a * middle_x - c * middle_y, 256 - d * middle_y))
        x += wide * a + gap
    return ('<g stroke-linejoin="round">' + paths(shapes, fill="#000", stroke="#000", stroke_width=2 * edge)
            + paths(shapes, fill=color, stroke=color, stroke_width=9) + "</g>")


def dev_plate():
    middle_x, middle_y, _, _ = center("DEV")
    a, b, c, d = 91.2, -1.92, 9.6, 96
    letters = outlines("DEV", (a, b, c, d, 256 - a * middle_x - c * middle_y, 421 - d * middle_y))
    return f'<rect x="136" y="374" width="240" height="92" rx="16" fill="{DEV}" stroke="#000" stroke-width="11"/>' + paths(letters, fill="#1A0D03")


def main():
    green, pink = [GREEN] * 7, [PINK] * 4
    logo("text-chat-banner", "Text Chat", 640, 360, (), [
        lettering("CHAT", CHAT, CHAT_SHADOW, pink, OUTLINE, 2), lettering("TEXT", TEXT, TEXT_SHADOW, green, OUTLINE, 2)])
    logo("text-chat-square", "Text Chat", 640, 640, (1.72, -60, -20), [
        word("TEXT", 1.2, 318, 196, green, 1.2), word("CHAT", 1.2, 318, 432, pink, 1.2)])
    logo("text-chat-overlay-banner", "Text Chat Overlay", 640, 480, (1.3, -30, -10), [
        word("TEXT", .84, 319, 94, green), word("CHAT", .84, 319, 226, pink), word("OVERLAY", .7, 319, 366, green, 1.12)])
    logo("text-chat-overlay-square", "Text Chat Overlay", 640, 640, (1.72, -60, -20), [
        word("TEXT", 1, 319, 132, green, 1.12), word("CHAT", 1, 319, 312, pink, 1.12), word("OVERLAY", .7, 319, 496, green, 1.46)])

    logo("text-chat-overlay-wide", "Text Chat Overlay", 640, 360, (1.0, 0, 0), [
        word("TEXT", .6, 172, 110, green, 1.25), word("CHAT", .6, 464, 102, pink, 1.25),
        word("OVERLAY", .72, 319, 247, green, 1.25)])
    text_chat = [("TEXT", GREEN), ("CHAT", PINK)]
    for crop, middle in ("", 160), ("-top", 62):
        nexus_banner(f"nexus-text-chat{crop}", "Text Chat", text_chat, .54, middle)
        nexus_banner(f"nexus-text-chat-overlay{crop}", "Text Chat Overlay", [*text_chat, ("OVERLAY", GREEN)], .385, middle)

    mixed, place = [GREEN, PINK, GREEN], (1.42, -60, -10)
    icon("text-chat-overlay", place, [word("TCO", 1.2, 254, 250, mixed, 1.66, 1.15)], 20, 74)
    icon("text-chat-overlay-dev", place, [word("TCO", 1.2, 254, 198, mixed, 1.28, 1.15, DEV), dev_plate()], 20, 74)
    icon("text-chat-overlay-small", (1.42, -230, -40), [small_letters("#FFF")], 16, 56, small=True)
    icon("text-chat-overlay-dev-small", (1.42, -230, -40), [small_letters(DEV)], 16, 56, small=True)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Compute the contrasts of the look's colours, as WCAG 2.2 defines them, in each theme.

It reads the themes of look/values.css and checks pairs of their colours: text needs 4.5 to 1
(success criterion 1.4.3), what is not text 3 to 1 (1.4.11). A translucent colour is laid over the
pair's ground first.

    python3 docs/mockups/editor/tools/contrast.py [dark light contrast]

It exits 1 when a pair fails, or names a colour that a theme lacks.
"""

import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent

# (foreground, ground, the ratio needed, what the pair is). A ground written "x/y" is x laid over y.
PAIRS = [
    ("text", "panel", 4.5, "text on a panel"),
    ("muted", "panel", 4.5, "a label on a panel"),
    ("faint", "panel", 4.5, "a hint, a unit, a placeholder on a panel"),
    ("text", "bg", 4.5, "text on the window's ground"),
    ("muted", "bg", 4.5, "a label on the window's ground"),
    ("faint", "bg", 4.5, "a hint on the window's ground"),
    ("text", "raised", 4.5, "text on a raised surface"),
    ("muted", "raised", 4.5, "a label on a raised surface"),
    ("text", "field/panel", 4.5, "a value in a field"),
    ("faint", "field/panel", 4.5, "a unit in a field"),
    ("text", "sel/panel", 4.5, "text on the selected row"),
    ("muted", "sel/panel", 4.5, "a label on the selected row"),
    ("accent", "panel", 4.5, "the accent as text (Revert)"),
    ("accent", "sel/panel", 3.0, "the bar of what is chosen, on its wash"),
    ("accent-ink", "accent-fill", 4.5, "text on the accent"),
    ("live-ink", "live-fill", 4.5, "Playing, on its button"),
    ("live", "panel", 4.5, "the game's time"),
    ("warn", "panel", 4.5, "a warning's level"),
    ("warn", "bg", 4.5, "an agent that asks to act, in the bar"),
    ("err", "panel", 4.5, "an error's level"),
    ("err", "bg", 3.0, "the icon of what is not cooked, in the status line"),
    ("agent", "panel", 4.5, "an agent's name"),
    ("focus", "panel", 3.0, "the ring of the keyboard's focus"),
    ("line-strong", "panel", 3.0, "the edge of a box to tick"),
    ("field", "panel", 3.0, "a field's own ground, where it has no edge"),
    ("ax-x", "field/panel", 3.0, "the X of a vector"),
    ("ax-y", "field/panel", 3.0, "the Y of a vector"),
    ("ax-z", "field/panel", 3.0, "the Z of a vector"),
    ("text", "float", 4.5, "text in a menu"),
    ("faint", "float", 4.5, "a hint in a menu"),
    ("text", "card", 4.5, "text on a card"),
    ("muted", "card", 4.5, "a label on a card"),
    ("faint", "card", 4.5, "a hint on a card"),
    ("agent", "card", 3.0, "the agent's icon on a card"),
    ("text", "fill", 4.5, "a button's name"),
    ("text", "fill-hover", 4.5, "a button's name, under the pointer"),
    ("muted", "raised-2", 4.5, "a label on what the person said"),
    ("text", "raised-2", 4.5, "what the person said"),
    ("accent", "on/raised", 3.0, "the tool in hand"),
    ("accent", "bg", 3.0, "the workspace's icon"),
    ("accent-ink", "accent-hover", 4.5, "text on the accent, under the pointer"),
    ("warn-ink", "warn-fill", 4.5, "Paused, on its button"),
    ("live", "live-soft/panel", 4.5, "Keep, beside a value of the game"),
    ("warn", "warn-soft/panel", 4.5, "Keep, beside a value of the game paused"),
    ("agent-ink", "agent-soft/panel", 4.5, "Ask, beside an error"),
    ("agent-ink", "agent-soft/err-soft/panel", 4.5, "Ask, on an error's row"),
    ("text", "err-soft/panel", 4.5, "an error's text on its row"),
    ("faint", "err-soft/panel", 4.5, "an error's time on its row"),
    ("err", "err-soft/panel", 4.5, "the count of errors"),
    ("err", "field/panel", 3.0, "the edge of a refused value"),
    ("text", "fill-a", 4.5, "a value over its range, a span of the CPU"),
    ("text", "soft-a", 4.5, "a clip's name"),
    ("text", "fill-c", 4.5, "a span of the GPU"),
    ("text", "soft-c", 4.5, "a sound's name"),
    ("bar-a", "panel", 3.0, "a bar of the CPU"),
    ("bar-c", "panel", 3.0, "a bar of the GPU"),
    ("fam-a", "panel", 3.0, "an icon of the family of levels and prefabs"),
    ("fam-b", "panel", 3.0, "an icon of the family of lights"),
    ("fam-c", "panel", 3.0, "an icon of the family of logic"),
    ("fam-a", "sel/panel", 3.0, "the same, on the selected row"),
    ("fam-b", "sel/panel", 3.0, "the same, on the selected row"),
    ("fam-c", "sel/panel", 3.0, "the same, on the selected row"),
    ("dim", "bg", 3.0, "the icon of a closed side"),
    ("dot", "panel", 3.0, "a line of information, a step done"),
    ("focus", "bg", 3.0, "the ring of the focus on the ground"),
    ("focus", "raised", 3.0, "the ring of the focus on a raised surface"),
]

# What misses its ratio by the owner's choice (2026-12-25): a field has no edge but in high contrast.
# It is printed as a miss each time, and fails nothing.
ACCEPTED = {("dark", "field", "panel"), ("light", "field", "panel")}
# The high-contrast theme draws an edge around each part, so its field needs no shade.
EDGES = [("edge", "panel", 3.0, "the edge of a tile, of a field"), ("edge", "bg", 3.0, "the edge of a tile"), ("accent", "sel", 3.0, "the edge of what is selected")]


def parse(value):
    """A colour as (r, g, b, alpha), or None for a value that is not one."""
    value = value.strip()
    match = re.fullmatch(r"#([0-9a-fA-F]{6})", value)
    if match:
        number = int(match.group(1), 16)
        return (number >> 16 & 255, number >> 8 & 255, number & 255, 1.0)
    match = re.fullmatch(r"rgba?\(([^)]+)\)", value)
    if match:
        parts = [part.strip() for part in match.group(1).split(",")]
        if len(parts) >= 3:
            try:
                return (*[float(part) for part in parts[:3]], float(parts[3]) if len(parts) > 3 else 1.0)
            except ValueError:
                return None
    return None


def variables(theme):
    """The colours of a theme: the dark one's, which the others change."""
    text = (HERE / "look" / "values.css").read_text()
    found = {}
    for name in dict.fromkeys(["dark", theme]):
        selector = r"^\.carbon, [^{]*\{" if name == "dark" else rf"^\.carbon\.t-{name} \{{"
        block = re.search(selector + r"(.*?)\n\}", text, re.S | re.M).group(1)
        for variable, value in re.findall(r"--([\w-]+):\s*([^;]+);", block):
            colour = parse(value)
            if colour:
                found[variable] = colour
    return found


def over(top, ground):
    alpha = top[3]
    return tuple(top[i] * alpha + ground[i] * (1 - alpha) for i in range(3)) + (1.0,)


def luminance(colour):
    def channel(value):
        value /= 255
        return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4

    r, g, b = (channel(colour[i]) for i in range(3))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(a, b):
    high, low = sorted((luminance(a), luminance(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def main():
    failed = 0
    for theme in sys.argv[1:] or ["dark", "light", "contrast"]:
        found = variables(theme)
        print(f"\n{theme}")
        # High contrast draws an edge around a field, so its shade alone need not tell it apart.
        pairs = [pair for pair in PAIRS if pair[0] != "field"] + EDGES if theme == "contrast" else PAIRS
        for fore, ground, needed, what in pairs:
            layers = ground.split("/")
            lacking = [name for name in (fore, *layers) if name not in found]
            if lacking:
                failed += 1
                print(f"  FAIL no colour named {', '.join(lacking)}: {what}")
                continue
            base = found[layers[-1]]
            for layer in reversed(layers[:-1]):
                base = over(found[layer], base)
            value = ratio(over(found[fore], base), base)
            passed = value >= needed
            accepted = (theme, fore, ground) in ACCEPTED
            failed += not passed and not accepted
            print(f"  {'ok  ' if passed else 'MISS' if accepted else 'FAIL'} {value:5.2f} (needs {needed:.1f})  {fore} on {ground}: {what}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

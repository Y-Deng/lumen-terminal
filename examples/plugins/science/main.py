"""Compute sample statistics for a visual selection. No external dependencies."""
import math
import re
import statistics
import subprocess
import sys

import lumen


def summary(text):
    fields = re.split(r"[,，;\s]+", text.strip())
    if not 2 <= len(fields) <= 4096:
        raise ValueError("Select 2 to 4096 numbers separated by commas or spaces.")
    values = [float(n) for n in fields]
    if not all(map(math.isfinite, values)):
        raise ValueError("Only finite measurements are supported.")
    mean, deviation = statistics.fmean(values), statistics.stdev(values)
    return rf"n={len(values)},\quad \bar{{x}}={mean:.6g},\quad s={deviation:.6g}"


def run():
    selected = lumen.editor.selection()
    tex = summary(selected.text)
    print(f"Sample statistics, lines {selected.start_line} - {selected.end_line}", flush=True)
    lumen.display.math(tex)
    lumen.editor.register(tex, target=selected.target)
    print('Result in Neovim register l. Press Esc and type "lp to paste.')


if __name__ == "__main__":
    try:
        run()
    except (OSError, ValueError, RuntimeError, LookupError, ArithmeticError, subprocess.SubprocessError) as error:
        print(f"Science: {error}")
        if sys.stdin.isatty():
            input("Press Enter to close.")
        sys.exit(1)
    if sys.stdin.isatty():
        input("Press Enter to close.")

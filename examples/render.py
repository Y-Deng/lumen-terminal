"""Run inside Lumen with Python 3.10+."""
import os
from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(os.environ["LUMEN_HOME"], "sdk")))
from lumen import display

display.math(r"f(x)=x^2")
display.table([["输入", "输出"], [2, 4], [3, 9]])
x = [n / 10 for n in range(11)]
display.plot(x, [n * n for n in x])

"""Freeze a Python importer with the host decoder, binding and MIT notice."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

from build_decoder import HOST_LIBRARY, ROOT


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("pyinstaller", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if len(args.pyinstaller) < 2 or args.pyinstaller[0] != "--":
        parser.error("pass the PyInstaller options and entry script after --")
    work = args.work_dir.resolve()
    binding = work / "python"
    subprocess.run([sys.executable, str(ROOT / "tools/build_decoder.py"),
                    "--target-dir", str(work / "cargo"), "--python-dir", str(binding)],
                   check=True)
    notice = binding / "recomp-compression-LICENSE.txt"
    subprocess.run([sys.executable, "-m", "PyInstaller",
                    "--paths", str(binding), "--hidden-import", "recomp_compression",
                    "--add-binary", str(binding / HOST_LIBRARY) + os.pathsep + ".",
                    "--add-data", str(notice) + os.pathsep + ".",
                    *args.pyinstaller[1:]], check=True)


if __name__ == "__main__":
    main()

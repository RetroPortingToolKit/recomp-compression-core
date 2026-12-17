"""Stage the decoder and its Python binding into an engine's tool directory."""
import argparse
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def stage(library, destination):
    if library.name not in {"recomp_compression_core.dll", "librecomp_compression_core.so",
                             "librecomp_compression_core.dylib"} or not library.is_file():
        raise ValueError("Expected the compiled compression core for this target")
    destination.mkdir(parents=True, exist_ok=True)
    shutil.copy2(library, destination / library.name)
    shutil.copy2(ROOT / "python/recomp_compression.py", destination)
    shutil.copy2(ROOT / "LICENSE", destination / "recomp-compression-LICENSE.txt")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("library", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    stage(args.library, args.destination)

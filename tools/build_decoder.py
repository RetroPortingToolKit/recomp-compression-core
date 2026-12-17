"""Developer build of the pinned library. Nothing here is shipped to players."""
import argparse
from functools import lru_cache
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys

from stage_python import ROOT, stage

HOST_LIBRARY = {"win32": "recomp_compression_core.dll",
                "darwin": "librecomp_compression_core.dylib"}.get(
                    sys.platform, "librecomp_compression_core.so")


def compile_library(target_dir, triple):
    command = ["cargo", "build", "--release", "--locked", "--lib",
               "--manifest-path", str(ROOT / "Cargo.toml"),
               "--target-dir", str(target_dir), "--target", triple]
    subprocess.run(command, cwd=ROOT, check=True)
    return target_dir / triple / "release"


@lru_cache(maxsize=None)
def load_host(build_dir):
    """Load this checkout's binding in a developer tool, never in a player."""
    host = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], cwd=ROOT, text=True).splitlines() if line.startswith("host:"))
    native = compile_library(Path(build_dir).resolve(), host)
    spec = importlib.util.spec_from_file_location("recomp_compression", ROOT / "python/recomp_compression.py")
    module = importlib.util.module_from_spec(spec)
    module._native_dir = native
    spec.loader.exec_module(module)
    return module


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--python-dir", type=Path)
    parser.add_argument("--native-dir", type=Path)
    parser.add_argument("--static", action="store_true", help="Also stage the native static archive")
    parser.add_argument("--mingw", action="store_true")
    parser.add_argument("--apple-arch", action="append")
    args = parser.parse_args()
    if args.static and not args.native_dir:
        parser.error("--static requires --native-dir")
    if not (args.python_dir or args.native_dir):
        parser.error("Choose a Python or native staging directory")
    target_dir = args.target_dir.resolve()
    host = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
    triples = [host]
    if args.mingw:
        triples = ["x86_64-pc-windows-gnu"]
    elif args.apple_arch:
        triples = [("aarch64" if arch == "arm64" else arch) + "-apple-darwin"
                   for arch in args.apple_arch]
    outputs = [compile_library(target_dir, t) for t in triples]
    name = HOST_LIBRARY
    if args.python_dir:
        stage(outputs[0] / name, args.python_dir)
    if args.native_dir:
        args.native_dir.mkdir(parents=True, exist_ok=True)
        files = [name]
        if args.static:
            files.append("recomp_compression_core.lib" if os.name == "nt" and not args.mingw
                         else "librecomp_compression_core.a")
        for filename in files:
            dest = args.native_dir / filename
            if len(outputs) > 1:
                subprocess.run(["lipo", "-create", *[p / filename for p in outputs], "-output", dest], check=True)
            else:
                shutil.copyfile(outputs[0] / filename, dest)
        if sys.platform == "darwin":
            subprocess.run(["install_name_tool", "-id", "@rpath/" + name, args.native_dir / name], check=True)
        if os.name == "nt":
            implib = "librecomp_compression_core.dll.a" if args.mingw else name + ".lib"
            shutil.copyfile(outputs[0] / implib, args.native_dir / implib)


if __name__ == "__main__":
    main()

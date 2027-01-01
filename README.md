# recomp-compression-core

Bounded whole-buffer decompression for Rust, C, C++ and Python callers. The crate has no third-party dependencies. Each caller selects a format and supplies its own input extent and maximum output size.

| Format | Header | Output and input accounting |
| --- | --- | --- |
| Yaz0 | Yaz0, big-endian size, 8 reserved bytes | Single stream, MSB first |
| MIO0 | MIO0, big-endian size and two offsets | End of the furthest of three streams, 32-bit flag words |
| Yay0 | Yay0, big-endian size and two offsets | As above, with extended lengths from the literal stream |
| LZ10 | 0x10, little-endian 24-bit size | Standard BIOS buffer form |
| LZ11 | 0x11, little-endian 24-bit size | Also accepts extended 32-bit size after a zero size field |
| VPK0 | vpk0, big-endian size, method 0 or 1 | Rounds the bit cursor up to a byte |
| Kosinski | Little-endian 16-bit descriptors | Eager descriptor refill and explicit end marker |
| Saxman | Raw, compressed extent supplied by caller | Zero-filled history and size-terminated pairs. Exclude a final unused byte when required by the loader. |
| Token LZSS | Parameter and big-endian 24-bit token count minus one | LSB-first literal flags and variable-width big-endian matches |
| GAM | GAM followed by NUL and a packed size | Complete last token. Use rcc_decode_gam_v1 to retrieve the original size and final descriptor state. |
| Enigma | Width, attribute mask and two words | Big-endian tile words. The caller adds its tile base. |
| Flagged LZ | Exact decoded size supplied by caller | 16-bit little-endian flags, 12-bit distances and 4-bit lengths. No trailing data. |
| Nemesis | Big-endian tile count and XOR flag | Packed nibbles with optional row XOR. Stop at the last complete tile. |

For Kosinski, Saxman, Token LZSS, GAM, Enigma, Flagged LZ and Nemesis, the returned size and expected length refer to the bytes actually produced. These formats reject clipping. The limit always bounds the full output.

## Developer build

For source-only Python tools, add the pinned core's `tools` directory to the
import path and call `build_decoder.load_host(build_directory)` once. This
builds for the developer's host even when the game targets another platform.
Use the staged binding below for packaged workers.

Android CMake builds with `RECOMP_COMPRESSION_BUILD_STATIC=ON` produce only
the target archive. Install the Rust standard library for the requested
Android ABI on the build host before configuring the consumer.

For a PyInstaller worker, run `python tools/freeze_python.py --work-dir BUILD/compression --`
followed by the normal PyInstaller arguments and entry script. This stages
the host decoder, Python binding and MIT license together in both one-file
and one-directory builds. For direct source use, put the resulting
`BUILD/compression/python` on `PYTHONPATH`.

Run `cargo build --release --locked`. The crate produces a Rust library, static library and shared library. For an explicit target, use the corresponding `target/<triple>/release` directory. Use the C header in `include` with that target's import or static library. With dynamic linking, stage the matching shared library with the executable and configure the loader path for the platform.

For Python tools, run `python tools/stage_python.py <compiled-library> <tools-directory>` during packaging. This stages the binding, the target library and the license together. Python loads the sibling file by absolute path. Players need no compiler or package installer.

### Engine integration

Pin this repository as a submodule. For a native application use
`add_subdirectory` and link `recomp-compression::core`. Stage
`$<TARGET_FILE:recomp-compression::core>` and the MIT license when
packaging. CMake builds the library in Release mode using Cargo. Build on
the target platform. MinGW needs the x86_64-pc-windows-gnu Rust target.
For a universal macOS library install both Apple targets before configuring.

For a self-contained executable, set `RECOMP_COMPRESSION_BUILD_STATIC` to
`ON` before `add_subdirectory` and link `recomp-compression::static`.
Include the MIT license with the executable. The build stages both library
forms for developers, but a static consumer ships without a decoder DLL.

For Python preparation tools run
`python tools/build_decoder.py --target-dir BUILD/cargo --python-dir BUILD/decoder`.
Put the resulting directory on the tool's import path. Copy its contents to
the player's Python tools directory only if the player uses Python decoding.
Both paths use the checked-in lockfile.

## Contract

Rust callers use `decode(format, input, Options::bounded(limit))` or `validate`. Set `expected` when the archive knows the exact output size. Pass a slice beginning at the header and ending at the physical file limit. A successful result reports the declared size and the number of input bytes consumed including the header. To obtain an absolute end, add the input offset with checked arithmetic. Trailing padding stays outside the consumed count.

C callers use `rcc_decode_v1` with `SIZE_MAX` for an unknown expected size. Release successful results with `rcc_release_v1`. The returned memory belongs to the library. Errors leave the result untouched. Validation checks the full stream and returns sizes without allocating an output buffer.

For MIO0 archives with a byte-packed flag stream, C callers can pass
`RCC_MIO0_BYTE_FLAGS`. This stops flag reads at the first link offset and
counts only the flag bytes read. The default uses 32-bit flag words.

Python callers import `decode` and a format constant from `recomp_compression`. The function returns a pair of immutable bytes and consumed length. With `validate=True` the first element is the decoded size. Malformed input raises ValueError.

Empty output and matches extending past the declaration are rejected by default. Enable `allow_empty` only for readers that accept an empty stream. The separate `clip_last_match` compatibility option supports legacy discovery readers that stop at the declared size mid-match. It never permits an invalid distance. No operation writes guest memory.

Engines own format identification, variant restrictions, address translation, archive integrity, tool staging, cache versions, and all hardware effects. Use the engine's existing streaming or BIOS implementation for interruptible jobs, timed bus transfers and register changes. Encoding and in-place patch planning remain with the caller.

## Switch static library

Install the Rust target with `rustup target add aarch64-unknown-none`.
When configuring with devkitPro Switch.cmake, set
`RECOMP_COMPRESSION_BUILD_STATIC=ON` before adding this directory and link
`recomp-compression::static`. The optimized archive uses the same C entry
points and codecs with allocation provided by newlib. The final application
links with devkitA64. Build Python decoder tools separately with the native
host toolchain.

## Provenance

Original Rust implementation of the six stream formats. Format behavior was checked against the n64llr transform and discovery readers, the GameCube REL and handheld readers, the DS whole-asset service, Wii original-program preparation and the Tomba 2 VPK reader. No game data is required to build the library.

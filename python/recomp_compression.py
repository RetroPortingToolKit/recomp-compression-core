"""Load the shared library staged alongside this module."""
import ctypes as ct
import sys
from pathlib import Path

YAZ0, MIO0, YAY0, LZ10, LZ11, VPK0, KOSINSKI, SAXMAN, TOKEN_LZSS, GAM, ENIGMA, NEMESIS, FLAGGED_LZ = range(1, 14)
_LIB = {"win32": "recomp_compression_core.dll",
        "darwin": "librecomp_compression_core.dylib"}.get(sys.platform, "librecomp_compression_core.so")
_lib = ct.CDLL(str(globals().get("_native_dir", Path(__file__).resolve().parent) / _LIB))
_size = ct.c_size_t
_max = _size(-1).value


class _Buffer(ct.Structure):
    _fields_ = [("data", ct.c_void_p), ("size", _size), ("consumed", _size)]


class _GamState(ct.Structure):
    _fields_ = [("size", ct.c_uint32), ("flags", ct.c_uint32)]


_lib.rcc_decode_gam_v1.argtypes = [ct.c_char_p, _size, _size, ct.POINTER(_Buffer), ct.POINTER(_GamState)]
_lib.rcc_decode_gam_v1.restype = ct.c_uint32
_lib.rcc_decode_v1.argtypes = [ct.c_uint32, ct.c_char_p, _size, _size, _size,
                               ct.c_uint32, ct.POINTER(_Buffer)]
_lib.rcc_decode_v1.restype = ct.c_uint32
_lib.rcc_release_v1.argtypes = [ct.POINTER(_Buffer)]
_lib.rcc_release_v1.restype = None


def decode_gam(data, limit):
    """Return the complete output, original GAM size and final descriptor."""
    if not isinstance(data, (bytes, bytearray, memoryview)):
        raise TypeError("A byte buffer is required")
    if not 0 <= limit <= _max:
        raise ValueError("Invalid output bound")
    source = bytes(data)
    out, state = _Buffer(), _GamState()
    status = _lib.rcc_decode_gam_v1(source, len(source), limit, ct.byref(out), ct.byref(state))
    if status:
        raise ValueError(f"GAM stream rejected ({status})")
    try:
        return ct.string_at(out.data, out.size), state.size, state.flags
    finally:
        _lib.rcc_release_v1(ct.byref(out))


def decode(fmt, data, limit, *, expected=None, allow_empty=False,
           clip_last_match=False, validate=False, saxman_full_window=False):
    """Return (bytes, consumed), or (decoded size, consumed) for validation."""
    if fmt not in range(1, 14) or not 0 <= limit <= _max:
        raise ValueError("Invalid format or output bound")
    if expected is not None and not 0 <= expected < _max:
        raise ValueError("Invalid expected size")
    if not isinstance(data, (bytes, bytearray, memoryview)):
        raise TypeError("A byte buffer is required")
    data = bytes(data)
    out = _Buffer()
    flags = int(bool(validate)) | (bool(allow_empty) << 1) | (bool(clip_last_match) << 2)
    flags |= int(bool(saxman_full_window)) << 4
    status = _lib.rcc_decode_v1(fmt, data, len(data), limit,
                                _max if expected is None else expected, flags, ct.byref(out))
    if status:
        error = ("", "invalid header", "truncated input", "unexpected size",
                 "invalid distance", "invalid length", "invalid tree",
                 "allocation failed", "invalid argument")[status]
        raise ValueError(f"Compressed stream rejected ({error})")
    try:
        result = out.size if validate else (ct.string_at(out.data, out.size) if out.size else b"")
        return result, out.consumed
    finally:
        _lib.rcc_release_v1(ct.byref(out))

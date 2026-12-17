"""Load the shared library staged alongside this module."""
import ctypes as ct
import sys
from pathlib import Path

YAZ0, MIO0, YAY0, LZ10, LZ11, VPK0 = range(1, 7)
_LIB = {"win32": "recomp_compression_core.dll",
        "darwin": "librecomp_compression_core.dylib"}.get(sys.platform, "librecomp_compression_core.so")
_lib = ct.CDLL(str(Path(__file__).resolve().with_name(_LIB)))
_size = ct.c_size_t
_max = _size(-1).value


class _Buffer(ct.Structure):
    _fields_ = [("data", ct.c_void_p), ("size", _size), ("consumed", _size)]


_lib.rcc_decode_v1.argtypes = [ct.c_uint32, ct.c_char_p, _size, _size, _size,
                               ct.c_uint32, ct.POINTER(_Buffer)]
_lib.rcc_decode_v1.restype = ct.c_uint32
_lib.rcc_release_v1.argtypes = [ct.POINTER(_Buffer)]
_lib.rcc_release_v1.restype = None


def decode(fmt, data, limit, *, expected=None, allow_empty=False,
           clip_last_match=False, validate=False):
    """Return (bytes, consumed), or (decoded size, consumed) for validation."""
    if fmt not in range(1, 7) or not 0 <= limit <= _max:
        raise ValueError("Invalid format or output bound")
    if expected is not None and not 0 <= expected < _max:
        raise ValueError("Invalid expected size")
    if not isinstance(data, (bytes, bytearray, memoryview)):
        raise TypeError("A byte buffer is required")
    data = bytes(data)
    out = _Buffer()
    flags = int(bool(validate)) | (bool(allow_empty) << 1) | (bool(clip_last_match) << 2)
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

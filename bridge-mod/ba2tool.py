from pathlib import Path
import struct
import zlib

HDR = '<4sI4sIQ'
REC = '<I4sIIQIII'

_CRC_TABLE = []
for _i in range(256):
    _c = _i
    for _ in range(8):
        _c = (_c >> 1) ^ 0xEDB88320 if (_c & 1) else (_c >> 1)
    _CRC_TABLE.append(_c)

def _btdx_hash(s: str) -> int:
    """Bethesda BTDX GNRL name/dir hash. Input is lowercased before hashing."""
    crc = 0
    for b in s.lower().encode('latin1'):
        crc = (crc >> 8) ^ _CRC_TABLE[(crc ^ b) & 0xFF]
    return crc & 0xFFFFFFFF

assert _btdx_hash("hudmenu")      == 0xd345aaf2
assert _btdx_hash("hudmodloader") == 0xaca8af8a
assert _btdx_hash("hudtools")     == 0x02e320a4
assert _btdx_hash("interface")    == 0xd2fdf873


def _read(ba2):
    d = Path(ba2).read_bytes()
    magic, ver, typ, fcount, nameoff = struct.unpack(HDR, d[:24])
    if magic != b'BTDX' or typ != b'GNRL':
        raise SystemExit(f'unsupported archive: magic={magic!r} type={typ!r} (only BTDX GNRL)')
    recs, off = [], 24
    for _ in range(fcount):
        recs.append(list(struct.unpack(REC, d[off:off + 36])))
        off += 36
    names, p = [], nameoff
    for _ in range(fcount):
        ln = struct.unpack('<H', d[p:p + 2])[0]; p += 2
        names.append(d[p:p + ln].decode('latin1')); p += ln
    return d, ver, typ, recs, names


def _raw_blob(d, record):
    """Return an archive record as uncompressed bytes."""
    _, _, _, _, foff, packed, unpacked, _ = record
    blob = d[foff:foff + (packed if packed else unpacked)]
    raw = zlib.decompress(blob) if packed else blob
    if len(raw) != unpacked:
        raise SystemExit(f'size mismatch in archive record: {len(raw)} != {unpacked}')
    return raw


def _entry_metadata(archive_path):
    """Return the GNRL metadata for a new archive path."""
    DEFAULT_FLAGS = 0x00100100
    SENTINEL = 0xBAADF00D
    archive_path = archive_path.replace('\\', '/')
    parts = archive_path.rsplit('/', 1)
    if len(parts) == 2:
        dir_part, file_part = parts
    else:
        dir_part, file_part = '', parts[0]
    stem, _, ext_str = file_part.rpartition('.')
    if not stem:
        stem = file_part
        ext_str = ''
    ext_bytes = (ext_str.lower() + '\x00')[:4].ljust(4, '\x00').encode('latin1')
    return (
        _btdx_hash(stem),
        ext_bytes,
        _btdx_hash(dir_part) if dir_part else 0,
        DEFAULT_FLAGS,
        SENTINEL,
    )


def create(out_ba2, entries):
    """Create a new BTDX GNRL ba2 from scratch.

    entries: list of 'archive/path/name.ext=localfile' strings.
    The archive path is used to compute nameHash (stem) and dirHash (directory).
    Flags default to 0x00100100 (standard interface SWF flags from HUDModLoader.ba2).
    """
    recs, blobs, names = [], [], []
    for kv in entries:
        archive_path, _, local_file = kv.partition('=')
        if not archive_path or not local_file or '=' not in kv:
            raise SystemExit(f'invalid entry (expected archive/path=file): {kv!r}')
        archive_path = archive_path.replace('\\', '/')
        name_hash, ext_bytes, dir_hash, default_flags, sentinel = _entry_metadata(archive_path)

        blob = Path(local_file).read_bytes()
        blobs.append(blob)
        recs.append((name_hash, ext_bytes, dir_hash, default_flags, sentinel))
        names.append(archive_path)

    fcount  = len(recs)
    cur_off = 24 + 36 * fcount
    recbytes, databytes = b'', b''
    for (nh, ext, dh, fl, sent), blob in zip(recs, blobs):
        recbytes += struct.pack(REC, nh, ext, dh, fl, cur_off, 0, len(blob), sent)
        databytes += blob
        cur_off   += len(blob)

    nameoff = cur_off
    nt = b''.join(struct.pack('<H', len(nm.encode('latin1'))) + nm.encode('latin1') for nm in names)
    out = struct.pack(HDR, b'BTDX', 1, b'GNRL', fcount, nameoff) + recbytes + databytes + nt
    Path(out_ba2).write_bytes(out)

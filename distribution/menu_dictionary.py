"""Share literal texture blocks across menu recipes; retain the original default-hi patch."""
import hashlib
import struct
import zlib


def operations(data):
    pos = 0
    while pos < len(data):
        start = pos
        opcode = data[pos]
        if opcode == 1:
            pos += 9
            yield start, pos, False
        elif opcode == 0:
            length, = struct.unpack_from('<I', data, pos + 1)
            pos += 5 + length
            yield start + 5, pos, True
        else:
            raise ValueError('Unknown standalone patch instruction')
        if pos > len(data):
            raise ValueError('Truncated patch')


def share_menu_patches(folder, manifest):
    menus = [f for f in manifest['Files'] if f['Path'].endswith('/01_common.tpf.dcx')]
    if len(menus) < 2:
        return
    base = next(f for f in menus if f['Path'] == 'menu/hi/01_common.tpf.dcx')
    raw = zlib.decompress((folder / base['Patch']).read_bytes(), -15)
    index = {}
    block = 65536
    for start, end, literal in operations(raw):
        if literal:
            for i in range(start, end, block):
                chunk = raw[i:min(i + block, end)]
                index.setdefault(hashlib.sha256(chunk).digest(), i)
    for menu in menus:
        if menu is base:
            continue
        path = folder / menu['Patch']
        data = zlib.decompress(path.read_bytes(), -15)
        encoder = zlib.compressobj(6, wbits=-15)
        output = bytearray()
        for start, end, literal in operations(data):
            if not literal:
                output.extend(encoder.compress(data[start:end]))
                continue
            for i in range(start, end, block):
                chunk = data[i:min(i + block, end)]
                at = index.get(hashlib.sha256(chunk).digest())
                if at is not None and raw[at:at + len(chunk)] == chunk:
                    record = struct.pack('<BII', 2, at, len(chunk))
                else:
                    record = struct.pack('<BI', 0, len(chunk)) + chunk
                output.extend(encoder.compress(record))
        output.extend(encoder.flush())
        if len(output) < path.stat().st_size:
            path.write_bytes(output)
            menu.update(UsesMenuDictionary=True, PatchHash=hashlib.sha256(output).hexdigest())
            manifest['Version'] = 2

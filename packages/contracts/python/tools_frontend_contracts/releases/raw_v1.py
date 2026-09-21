"""Frozen raw-codec/v1 artifact-reader policy (Python capture).

Self-contained strict traversal, presence probe, budget accounting and
complete-tuple payload dispatch. Resolves nothing from mutable generated
modules and touches no global sys.modules state. Do not edit; changes require
a new release.
"""
import math
import struct

MAX_BYTES = 16777216
MAX_DEPTH = 64
MAX_TABLES = 100000
MAX_APPARENT_BYTES = 67108864
MAX_STRING_BYTES = 16777216


def _fail(message):
    raise ValueError(message)


def normalize_limits(limits=None):
    limits = dict(limits or {})
    def pick(name, bound, minimum=1):
        value = limits.pop(name, None)
        if value is None:
            return bound
        # bool is a subclass of int; it is not an admitted limit value.
        if type(value) is not int or value < minimum or value > bound:
            _fail('Invalid decode limits')
        return value
    normalized = {
        'max_bytes': pick('max_bytes', MAX_BYTES, 8),
        'max_depth': pick('max_depth', MAX_DEPTH),
        'max_tables': pick('max_tables', MAX_TABLES),
        'max_apparent_bytes': pick('max_apparent_bytes', MAX_APPARENT_BYTES),
        'max_string_bytes': pick('max_string_bytes', MAX_STRING_BYTES),
    }
    string_limits = limits.pop('string_limits', {}) or {}
    if not isinstance(string_limits, dict) or any(type(n) is not int or not 1 <= n <= MAX_STRING_BYTES for n in string_limits.values()):
        _fail('Invalid string limits')
    if limits:
        _fail('Unknown decode limit')
    normalized['string_limits'] = dict(string_limits)
    return normalized


def normalize_budget(budget, limits):
    budget = {'tables': 0, 'apparent_bytes': 0} if budget is None else budget
    if not isinstance(budget, dict):
        _fail('Invalid decode budget')
    if type(budget.get('tables')) is not int or not 0 <= budget['tables'] <= limits['max_tables']:
        _fail('Invalid decode budget')
    if type(budget.get('apparent_bytes')) is not int or not 0 <= budget['apparent_bytes'] <= limits['max_apparent_bytes']:
        _fail('Invalid decode budget')
    return budget


def normalize_depth(depth, limits):
    if type(depth) is not int or not 0 <= depth < limits['max_depth']:
        _fail('Invalid decode depth')
    return depth


def owned_bytes(data, max_bytes=MAX_BYTES):
    """Copy caller-mutable inputs before verification; reject unusual buffers."""
    if isinstance(data, memoryview):
        if not data.contiguous:
            _fail('Unsupported noncontiguous buffer')
        data = data.tobytes()
    elif isinstance(data, bytearray):
        data = bytes(data)
    elif not isinstance(data, bytes):
        _fail('Expected bytes')
    if len(data) > max_bytes:
        _fail('Invalid buffer size')
    return data


def table_field_present(data, table_offset, field_id):
    """Checked vtable/field bounds probe; never guesses presence from length."""
    if type(table_offset) is not int or type(field_id) is not int or not 0 <= field_id <= 65535:
        _fail('Invalid field reference')
    if table_offset < 0 or table_offset + 4 > len(data) or table_offset % 4:
        _fail('Invalid table offset')
    signed = struct.unpack_from('<i', data, table_offset)[0]
    vtable = table_offset - signed
    if vtable < 0 or vtable % 2 or vtable + 4 > len(data):
        _fail('Invalid vtable')
    size, object_size = struct.unpack_from('<HH', data, vtable)
    if size < 4 or size % 2 or object_size < 4:
        _fail('Invalid vtable')
    if vtable + size > len(data) or table_offset + object_size > len(data):
        _fail('Buffer bounds violation')
    slot = 4 + field_id * 2
    return slot < size and struct.unpack_from('<H', data, vtable + slot)[0] != 0


INT_WIDTHS = {'Bool': 1, 'Byte': 1, 'UByte': 1, 'Short': 2, 'UShort': 2, 'Int': 4, 'UInt': 4, 'Long': 8, 'ULong': 8}
FORMATS = {'Bool': 'B', 'UByte': 'B', 'Byte': 'b', 'UShort': 'H', 'Short': 'h', 'UInt': 'I', 'Int': 'i', 'ULong': 'Q', 'Long': 'q', 'Float': 'f', 'Double': 'd'}


def verify(metadata, root, data, limits=None, budget=None, initial_depth=0):
    """Bounded strict verification of one buffer: identifier, enum membership,
    presence, UTF-8, canonical bools, finite floats, ranges/alignment/offsets,
    shared cumulative budget and depth. The caller's budget dict is charged and
    never reset."""
    limits = normalize_limits(limits)
    budget = normalize_budget(budget, limits)
    depth = normalize_depth(initial_depth, limits)
    data = owned_bytes(data, limits['max_bytes'])
    if len(data) < 4:
        _fail('Invalid buffer size')
    objects = metadata.get('objects')
    if not isinstance(objects, dict) or root not in objects:
        _fail('Unknown root')
    identifier = metadata.get('identifiers', {}).get(root)
    if identifier is not None and data[4:8] != identifier.encode('ascii'):
        _fail('Invalid root identifier')

    def charge(count):
        budget['apparent_bytes'] += count
        if budget['apparent_bytes'] > limits['max_apparent_bytes']:
            _fail('Apparent size limit exceeded')

    def bounds(p, n):
        if type(p) is not int or type(n) is not int or p < 0 or n < 0 or p + n > len(data):
            _fail('Buffer bounds violation')

    def read(fmt, p):
        width = struct.calcsize(fmt)
        bounds(p, width)
        if p % width:
            _fail('Misaligned field')
        return struct.unpack_from('<' + fmt, data, p)[0]

    def u16(p):
        return read('H', p)

    def u32(p):
        return read('I', p)

    def indirect(p):
        offset = u32(p)
        if offset < 4:
            _fail('Invalid offset')
        return p + offset

    def width(base):
        if base in FORMATS:
            return struct.calcsize(FORMATS[base])
        if base in ('String', 'Obj', 'Vector'):
            return 4
        _fail('Unsupported descriptor type')

    def enum_values(t, base):
        if base not in INT_WIDTHS or base == 'Bool':
            return None
        index = t.get('index', -1)
        if type(index) is not int or index < 0:
            return None
        values = metadata.get('enums', {}).get(str(index), {}).get('values')
        return list(values.values()) if isinstance(values, dict) else None

    def enum_member(t, base, p):
        values = enum_values(t, base)
        if values is None:
            return
        v = read(FORMATS[base], p)
        if v not in values:
            _fail('Unknown enum value')

    def enum_default(f):
        t = f['type']
        values = enum_values(t, t.get('base_type'))
        if values is not None and f.get('default_integer', 0) not in values:
            _fail('Unknown enum value')

    def scalar(t, base, p):
        w = width(base)
        bounds(p, w)
        if p % w:
            _fail('Misaligned field')
        if base == 'Bool':
            if data[p] > 1:
                _fail('Invalid bool')
        elif base in ('Float', 'Double'):
            if not math.isfinite(struct.unpack_from('<' + FORMATS[base], data, p)[0]):
                _fail('Expected finite physical quantity')

    def string(p, name):
        start = indirect(p)
        n = u32(start)
        if n > limits['string_limits'].get(name, limits['max_string_bytes']):
            _fail('String byte limit exceeded')
        bounds(start + 4, n + 1)
        charge(n + 5)
        if data[start + 4 + n] != 0:
            _fail('Missing string terminator')
        data[start + 4:start + 4 + n].decode('utf-8')

    def table(name, p, depth):
        if depth >= limits['max_depth']:
            _fail('Maximum nesting depth exceeded')
        budget['tables'] += 1
        if budget['tables'] > limits['max_tables']:
            _fail('Table limit exceeded')
        vt = p - read('i', p)
        if vt < 0:
            _fail('Invalid vtable')
        size = u16(vt)
        object_size = u16(vt + 2)
        if size < 4 or size % 2 or object_size < 4:
            _fail('Invalid vtable')
        bounds(vt, size)
        bounds(p, object_size)
        charge(size + object_size)
        fields = objects.get(name, {}).get('fields')
        if not isinstance(fields, list):
            _fail('Unknown root')
        for f in fields:
            if f.get('deprecated'):
                continue
            t = f['type']
            base = t['base_type']
            slot = 4 + f['id'] * 2
            offset = u16(vt + slot) if slot < size else 0
            if offset == 0:
                if f.get('required'):
                    _fail('Required field absent')
                enum_default(f)
                continue
            w = width(base)
            if offset < 4 or offset + w > object_size:
                _fail('Field outside table')
            at = p + offset
            if base == 'Obj':
                table(t['object'], indirect(at), depth + 1)
            elif base == 'String':
                string(at, f['name'])
            elif base == 'Vector':
                start = indirect(at)
                n = u32(start)
                if n > 1000000:
                    _fail('Vector limit exceeded')
                element = t['element']
                ew = width(element)
                data_start = start + 4
                bounds(data_start, n * ew)
                if data_start % ew:
                    _fail('Misaligned vector data')
                charge(4 + n * ew)
                for i in range(n):
                    at = data_start + i * ew
                    if element == 'Obj':
                        table(t['object'], indirect(at), depth + 1)
                    elif element == 'String':
                        string(at, f['name'])
                    else:
                        scalar(t, element, at)
                        enum_member(t, element, at)
            else:
                scalar(t, base, at)
                enum_member(t, base, at)

    table(root, indirect(0), depth)


class RegisteredRawCodec:
    """One bundle's generated metadata plus its strict raw verifier entrypoint."""

    def __init__(self, metadata, verify_root):
        if not callable(verify_root):
            _fail('Invalid raw codec registration')
        self.metadata = metadata
        self.verify_root = verify_root


class RawPayloadDispatch:
    def __init__(self, codecs):
        self._entries = {}
        pairs = {}
        for codec in codecs:
            metadata = codec.metadata
            catalog = metadata.get('payload_catalog') or {}
            digest = metadata.get('descriptor_sha256')
            if not isinstance(digest, str) or not digest:
                _fail('Missing descriptor digest')
            for key, record in catalog.items():
                parts = key.split('|')
                if len(parts) != 2 or not all(parts):
                    _fail('Invalid binding')
                revision, kind = parts
                if not isinstance(record, dict) or any(
                    not isinstance(record.get(field), str) or not record[field] or '|' in record[field]
                    for field in ('catalog_revision', 'kind', 'descriptor_sha256', 'root')
                ):
                    _fail('Malformed payload registration')
                if record['catalog_revision'] != revision or record['kind'] != kind:
                    _fail('Payload registration does not match its catalog key')
                if record['descriptor_sha256'] != digest:
                    _fail('Payload registration digest must be the bundle digest')
                root = record['root']
                obj = metadata.get('objects', {}).get(root)
                namespace = obj.get('namespace') if isinstance(obj, dict) else None
                if not isinstance(namespace, str) or record.get('input_type') != namespace + '.' + root:
                    _fail('Payload registration must name a qualified bundle root')
                tuple_key = (revision, kind, digest, root)
                if tuple_key in self._entries:
                    _fail('Duplicate payload registration')
                pair = (revision, kind)
                if pair in pairs and pairs[pair] != (digest, root):
                    _fail('Conflicting payload registration for catalog/kind')
                pairs[pair] = (digest, root)
                self._entries[tuple_key] = codec.verify_root

    def verify_with_budget(self, binding, data, limits=None, budget=None, initial_depth=0):
        """The full tuple selects the verifier; there is no latest-reader fallback."""
        if not isinstance(binding, dict):
            _fail('SCHEMA_INCOMPATIBLE: unknown payload registration')
        tuple_key = (
            binding.get('catalog_revision'), binding.get('kind'),
            binding.get('descriptor_sha256'), binding.get('root'))
        if tuple_key not in self._entries:
            _fail('SCHEMA_INCOMPATIBLE: unknown payload registration')
        self._entries[tuple_key](binding['root'], data, limits, budget, initial_depth)

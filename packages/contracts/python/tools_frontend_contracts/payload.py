"""Immutable raw payload registration: the complete (catalog_revision, kind,
descriptor_sha256, root) tuple selects one retained reader before bytes are
examined. Raw registrations are not operation capabilities and share no
dispatch path with CatalogDispatch."""


def _fail(message):
    raise ValueError(message)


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

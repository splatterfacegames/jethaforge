"""Immutable in-process evidence records; these are not serialized wire models."""
from dataclasses import dataclass, field
from pathlib import Path

IDENTITY = (1., 0., 0., 0., 1., 0., 0., 0., 1.)


class DocumentError(ValueError):
    def __init__(self, code: str, message: str):
        super().__init__(message)
        self.code = code


@dataclass(frozen=True)
class DecodeLimits:
    max_bytes: int = 256 * 1024 * 1024
    max_pages: int = 512
    max_pixels: int = 100_000_000
    max_segments: int = 500_000
    max_text: int = 250_000
    max_depth: int = 32

    def __post_init__(self):
        if any(type(v) is not int or v < 1 for v in vars(self).values()):
            raise ValueError('Decode limits must be positive integers')

    def check_bytes(self, data: bytes):
        if not isinstance(data, bytes):
            raise DocumentError('source_invalid', 'Source must be immutable bytes')
        if not data or len(data) > self.max_bytes:
            raise DocumentError('source_limit_exceeded', 'Source byte count is empty or exceeds limit')


@dataclass(frozen=True)
class Diagnostic:
    code: str
    message: str
    page_index: int | None = None
    source_ref: str | None = None
    region: tuple[float, float, float, float] | None = None


@dataclass(frozen=True)
class PageInfo:
    index: int
    width: float
    height: float
    space: str
    rotation: int = 0
    user_unit: float | None = None
    metres_per_unit: float | None = None
    media_box: tuple[float, float, float, float] | None = None
    crop_box: tuple[float, float, float, float] | None = None
    dpi: tuple[float, float] | None = None
    source_to_image: tuple[float, ...] = IDENTITY
    effective_box: tuple[float, float, float, float] | None = None


@dataclass(frozen=True)
class PathSegment:
    kind: str
    points: tuple[tuple[float, float], ...] = ()


@dataclass(frozen=True)
class ClipPath:
    segments: tuple[PathSegment, ...]
    fill_rule: str = 'nonzero'


@dataclass(frozen=True)
class VectorPath:
    source_ref: str
    segments: tuple[PathSegment, ...]
    stroke_width: float | None
    stroke_color: tuple[float, ...] | None
    fill_color: tuple[float, ...] | None
    dash: tuple[float, ...]
    fill_rule: str
    clips: tuple[ClipPath, ...]
    layer_refs: tuple[str, ...]
    matrix: tuple[float, ...] = IDENTITY
    dash_phase: float = 0.
    line_cap: str = 'butt'
    line_join: str = 'miter'
    miter_limit: float = 10.


@dataclass(frozen=True)
class TextToken:
    text: str
    box: tuple[float, float, float, float]
    source_ref: str
    confidence: float | None = None


@dataclass(frozen=True)
class LayerInfo:
    ref: str
    name: str
    visible: bool | None
    membership: str | None = None


@dataclass(frozen=True)
class PageEvidence:
    page: PageInfo
    paths: tuple[VectorPath, ...] = ()
    tokens: tuple[TextToken, ...] = ()
    layers: tuple[LayerInfo, ...] = ()
    diagnostics: tuple[Diagnostic, ...] = ()


@dataclass(frozen=True)
class DocumentEvidence:
    sha256: str
    media_type: str
    pages: tuple[PageInfo, ...]
    diagnostics: tuple[Diagnostic, ...] = ()


@dataclass(frozen=True)
class RasterFrame:
    png: bytes
    page: PageInfo
    diagnostics: tuple[Diagnostic, ...] = ()


@dataclass(frozen=True)
class OcrRuntime:
    executable: Path
    tessdata: Path
    engine_sha256: str
    model_sha256: tuple[tuple[str, str], ...]
    resource_sha256: tuple[tuple[str, str], ...] = ()
    unavailable_models: tuple[tuple[str, str], ...] = ()


@dataclass(frozen=True)
class OcrResult:
    tokens: tuple[TextToken, ...]
    tsv: bytes
    hocr: bytes
    producer: str
    diagnostics: tuple[Diagnostic, ...] = ()

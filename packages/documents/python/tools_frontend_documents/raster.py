"""Bounded image decoding with explicit original-pixel orientation transforms."""
from dataclasses import replace
from hashlib import sha256
from io import BytesIO
import math
import warnings
from PIL import Image, ImageOps
from .models import DecodeLimits, Diagnostic, DocumentError, DocumentEvidence, PageInfo, RasterFrame

FORMATS = {'PNG': 'image/png', 'JPEG': 'image/jpeg', 'TIFF': 'image/tiff',
           'BMP': 'image/bmp', 'WEBP': 'image/webp'}


def _orientation(orientation, width, height):
    return {
        1: (1.,0.,0.,0.,1.,0.,0.,0.,1.),
        2: (-1.,0.,float(width),0.,1.,0.,0.,0.,1.),
        3: (-1.,0.,float(width),0.,-1.,float(height),0.,0.,1.),
        4: (1.,0.,0.,0.,-1.,float(height),0.,0.,1.),
        5: (0.,1.,0.,1.,0.,0.,0.,0.,1.),
        6: (0.,-1.,float(height),1.,0.,0.,0.,0.,1.),
        7: (0.,-1.,float(height),-1.,0.,float(width),0.,0.,1.),
        8: (0.,1.,0.,-1.,0.,float(width),0.,0.,1.),
    }.get(orientation)


def _page(image, index, limits):
    width, height = image.size
    # TIFF exposes oriented .size before load, while source observations belong
    # to the stored image plane described by ImageWidth/ImageLength tags.
    if image.format == 'TIFF':
        width, height = int(image.tag_v2[256]), int(image.tag_v2[257])
    if width < 1 or height < 1 or width * height > limits.max_pixels:
        raise DocumentError('source_limit_exceeded', 'Decoded image dimensions exceed the pixel budget')
    orientation = int(image.getexif().get(274, 1))
    transform = _orientation(orientation, width, height)
    diagnostics = []
    if transform is None:
        transform = _orientation(1, width, height)
        diagnostics.append(Diagnostic('orientation_unknown', 'Unsupported EXIF orientation retained', index))
    dpi = image.info.get('dpi')
    if dpi is not None:
        try:
            dpi = tuple(float(v) for v in dpi)
            if len(dpi) != 2 or not all(math.isfinite(v) and v > 0 for v in dpi): raise ValueError()
        except (TypeError, ValueError):
            dpi = None
            diagnostics.append(Diagnostic('resolution_metadata_invalid', 'Image DPI metadata is invalid', index))
    return PageInfo(index, width, height, 'pixel_top_left', dpi=dpi, source_to_image=transform), diagnostics


def _open(data, limits):
    limits.check_bytes(data)
    image = Image.open(BytesIO(data))
    if image.format not in FORMATS:
        image.close()
        raise DocumentError('source_format_unsupported', 'Supported raster formats are PNG, JPEG, TIFF, BMP and WebP')
    return image


def inspect_raster(data: bytes, limits: DecodeLimits = DecodeLimits()) -> DocumentEvidence:
    try:
        with warnings.catch_warnings():
            warnings.simplefilter('error', Image.DecompressionBombWarning)
            with _open(data, limits) as image:
                media = FORMATS[image.format]
                count = getattr(image, 'n_frames', 1)
                if count > limits.max_pages: raise DocumentError('source_limit_exceeded', 'Image frame count exceeds limit')
                pages, diagnostics = [], []
                for index in range(count):
                    image.seek(index)
                    page, notes = _page(image, index, limits)
                    pages.append(page); diagnostics.extend(notes)
                return DocumentEvidence(sha256(data).hexdigest(), media, tuple(pages), tuple(diagnostics))
    except DocumentError: raise
    except Exception as error:
        raise DocumentError('source_decode_failed', str(error)) from error


def decode_raster(data: bytes, frame_index: int = 0, limits: DecodeLimits = DecodeLimits()) -> RasterFrame:
    document = inspect_raster(data, limits)
    if type(frame_index) is not int or not 0 <= frame_index < len(document.pages):
        raise DocumentError('page_not_found', 'Requested raster frame does not exist')
    try:
        with _open(data, limits) as image:
            image.seek(frame_index)
            # TIFF's decoder applies orientation during load; ImageOps accounts for
            # the remaining EXIF transform. PNG/JPEG use ImageOps directly.
            oriented = ImageOps.exif_transpose(image)
            has_alpha = 'A' in oriented.getbands() or 'transparency' in oriented.info
            out = BytesIO(); oriented.convert('RGBA' if has_alpha else 'RGB').save(out, format='PNG')
            return RasterFrame(out.getvalue(), document.pages[frame_index], document.diagnostics)
    except DocumentError: raise
    except Exception as error:
        raise DocumentError('source_decode_failed', str(error)) from error

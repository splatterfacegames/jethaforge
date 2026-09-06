"""Native PDF evidence and independent PDFium rendering.

Paths retain clipping constraints; they are not falsely described as clipped
authored contours. Unsupported graphics operations produce source-local findings.
"""
from copy import deepcopy
from dataclasses import replace
from hashlib import sha256
from io import BytesIO
import math
from threading import RLock
import pypdfium2 as pdfium
from pypdf import PdfReader
from pypdf.generic import ContentStream
from .models import (IDENTITY, DecodeLimits, Diagnostic, DocumentError, DocumentEvidence,
                     PageInfo, PageEvidence, PathSegment, ClipPath, VectorPath,
                     TextToken, LayerInfo, RasterFrame)

_PDFIUM_LOCK = RLock()  # PDFium calls may not run concurrently, even across documents.


def _numbers(values):
    result = tuple(float(v) for v in values)
    if not all(math.isfinite(v) for v in result):
        raise DocumentError('source_invalid', 'PDF geometry contains nonfinite numbers')
    return result


def _matrix(values):
    a,b,c,d,e,f = _numbers(values)
    return (a,c,e,b,d,f,0.,0.,1.)


def _mul(a, b):
    return _numbers(sum(a[r*3+k]*b[k*3+c] for k in range(3)) for r in range(3) for c in range(3))


def _point(matrix, x, y):
    return _numbers((matrix[0]*float(x)+matrix[1]*float(y)+matrix[2],
                     matrix[3]*float(x)+matrix[4]*float(y)+matrix[5]))


def _rectangle(box, matrix=IDENTITY):
    left,bottom,right,top = _numbers(box)
    return (PathSegment('move', (_point(matrix,left,bottom),)),
            PathSegment('line', (_point(matrix,right,bottom),)),
            PathSegment('line', (_point(matrix,right,top),)),
            PathSegment('line', (_point(matrix,left,top),)), PathSegment('close'))


def _ref(value):
    indirect = getattr(value, 'indirect_reference', None) or value
    if hasattr(indirect, 'idnum'): return f'{indirect.idnum}:{indirect.generation}'
    return 'direct'


def _object(value):
    return value.get_object() if hasattr(value, 'get_object') else value


def _reader(data, limits):
    limits.check_bytes(data)
    try:
        reader = PdfReader(BytesIO(data), strict=True)
        if reader.is_encrypted: raise DocumentError('pdf_password_required', 'Encrypted PDF requires a supported password workflow')
        if len(reader.pages) > limits.max_pages: raise DocumentError('source_limit_exceeded', 'PDF page count exceeds limit')
        return reader
    except DocumentError: raise
    except Exception as error: raise DocumentError('source_decode_failed', str(error)) from error


def _info(page, index):
    media = _numbers(page.mediabox)
    crop = _numbers(page.cropbox)
    unit = float(page.user_unit)
    rotation = int(page.rotation)
    if unit <= 0 or not math.isfinite(unit) or rotation % 90:
        raise DocumentError('source_invalid', 'Invalid PDF page unit or rotation')
    if media[2] <= media[0] or media[3] <= media[1] or crop[2] <= crop[0] or crop[3] <= crop[1]:
        raise DocumentError('source_invalid', 'Invalid PDF page boxes')
    effective = (max(media[0],crop[0]),max(media[1],crop[1]),
                 min(media[2],crop[2]),min(media[3],crop[3]))
    if effective[2] <= effective[0] or effective[3] <= effective[1]:
        raise DocumentError('source_invalid', 'PDF CropBox and MediaBox have no visible intersection')
    return PageInfo(index, media[2]-media[0], media[3]-media[1], 'pdf_user_space',
                    rotation % 360, unit, unit*.0254/72., media, crop,effective_box=effective)


def inspect_pdf(data: bytes, limits: DecodeLimits = DecodeLimits()) -> DocumentEvidence:
    reader = _reader(data, limits)
    try:
        return DocumentEvidence(sha256(data).hexdigest(), 'application/pdf',
                                tuple(_info(p,i) for i,p in enumerate(reader.pages)))
    except DocumentError: raise
    except Exception as error: raise DocumentError('source_decode_failed', str(error)) from error


def _layers(reader):
    properties = _object(reader.trailer['/Root'].get('/OCProperties', {}))
    config = _object(properties.get('/D', {}))
    off = {_ref(x) for x in config.get('/OFF', [])}
    on = {_ref(x) for x in config.get('/ON', [])}
    base = config.get('/BaseState', '/ON')
    result = {}
    for ref in properties.get('/OCGs', []):
        obj = _object(ref); key = _ref(ref)
        visible = (True if key in on else False if key in off else
                   True if base == '/ON' else False if base == '/OFF' else None)
        result[key] = LayerInfo(key, str(obj.get('/Name', 'Unnamed layer')), visible)
    return result


class _Extractor:
    def __init__(self, reader, page, info, limits):
        self.reader, self.page, self.info, self.limits = reader, page, info, limits
        self.paths, self.diagnostics = [], []
        self.layers = _layers(reader)
        self.segment_count = 0

    def diagnostic(self, code, message, ref):
        self.diagnostics.append(Diagnostic(code, message, self.info.index, ref))

    def layer(self, value, source):
        obj = _object(value)
        if not isinstance(obj, dict):
            self.diagnostic('pdf_layer_unresolved', 'Marked content property is not a dictionary', source)
            return None
        key = _ref(value)
        if key == 'direct': key = source + '/direct-layer'
        if key not in self.layers:
            if obj.get('/Type') == '/OCG':
                self.layers[key] = LayerInfo(key, str(obj.get('/Name', 'Unnamed layer')), None)
            elif obj.get('/Type') == '/OCMD':
                members = obj.get('/OCGs', [])
                if not isinstance(members, list): members = [members]
                policy = str(obj.get('/P', '/AnyOn'))
                # Preserve boolean visibility expressions; no nearest-layer guess.
                self.layers[key] = LayerInfo(key, 'Optional content membership', None,
                                            f'{policy}: {",".join(_ref(v) for v in members)}; VE={obj.get("/VE")}')
            else:
                self.diagnostic('pdf_layer_unresolved', 'Unsupported optional-content association', source)
                return None
        return key

    def walk(self, stream, resources, prefix, state, depth=0, ancestors=()):
        if depth > self.limits.max_depth: raise DocumentError('source_limit_exceeded', 'PDF Form depth exceeds limit')
        if stream is None: return
        content = ContentStream(stream, self.reader)
        if len(content.get_data()) > self.limits.max_bytes: raise DocumentError('source_limit_exceeded', 'Expanded PDF stream exceeds limit')
        stack, marked, path = [], [], []
        pending_clip, current, start = None, None, None
        for index,(args,op) in enumerate(content.operations):
            source = f'{prefix}/op:{index}'
            transform = state['matrix']
            if op == b'q':
                if depth + len(stack) >= self.limits.max_depth:
                    raise DocumentError('source_limit_exceeded','PDF graphics-state depth exceeds limit')
                stack.append(deepcopy(state))
            elif op == b'Q':
                if not stack: raise DocumentError('source_invalid', 'Unbalanced PDF graphics stack')
                state = stack.pop()
            elif op == b'cm': state['matrix'] = _mul(transform, _matrix(args))
            elif op in (b'm', b'l'):
                point = _point(transform, *args)
                if op == b'm': start = point
                elif current is None: raise DocumentError('source_invalid', 'PDF line has no current point')
                path.append(PathSegment('move' if op == b'm' else 'line', (point,))); current = point
            elif op in (b'c', b'v', b'y'):
                if current is None: raise DocumentError('source_invalid', 'PDF curve has no current point')
                points = tuple(_point(transform, args[n], args[n+1]) for n in range(0,len(args),2))
                if op == b'v': points = (current, *points)
                elif op == b'y': points = (*points, points[-1])
                if len(points) != 3: raise DocumentError('source_invalid', 'Invalid cubic PDF operator')
                path.append(PathSegment('cubic', points)); current = points[-1]
            elif op == b'h':
                if start is None: raise DocumentError('source_invalid', 'PDF closure has no subpath')
                path.append(PathSegment('close')); current = start
            elif op == b're':
                x,y,w,h = _numbers(args)
                path.extend(_rectangle((x,y,x+w,y+h),transform)); current = start = _point(transform,x,y)
            elif op in (b'W',b'W*'): pending_clip = 'evenodd' if op == b'W*' else 'nonzero'
            elif op in (b'S',b's',b'f',b'F',b'f*',b'B',b'B*',b'b',b'b*',b'n'):
                if op in (b's',b'b',b'b*'):
                    self.segment_count += 1
                    if self.segment_count > self.limits.max_segments:
                        raise DocumentError('source_limit_exceeded','PDF segment count exceeds limit')
                    path.append(PathSegment('close'))
                if path and op != b'n':
                    stroke = op in (b'S',b's',b'B',b'B*',b'b',b'b*')
                    fill = op not in (b'S',b's')
                    self.paths.append(VectorPath(source,tuple(path),state['width'] if stroke else None,
                        state['stroke'] if stroke else None,state['fill'] if fill else None,state['dash'],
                        'evenodd' if b'*' in op else 'nonzero',tuple(state['clips']),
                        tuple(state['layers'] + [x for x in marked if x]),state['matrix'],state['dash_phase'],
                        state['line_cap'],state['line_join'],state['miter_limit']))
                if pending_clip and path: state['clips'].append(ClipPath(tuple(path),pending_clip))
                path, current, start, pending_clip = [], None, None, None
            elif op == b'w':
                state['width'] = _numbers(args)[0]
                if state['width'] < 0: raise DocumentError('source_invalid', 'Negative PDF line width')
            elif op in (b'J',b'j'):
                values = _numbers(args)
                if len(values) != 1 or values[0] not in (0.,1.,2.):
                    raise DocumentError('source_invalid','Invalid PDF line cap or join')
                key,names = ('line_cap',('butt','round','square')) if op == b'J' else ('line_join',('miter','round','bevel'))
                state[key] = names[int(values[0])]
            elif op == b'M':
                values = _numbers(args)
                if len(values) != 1 or values[0] < 1.:
                    raise DocumentError('source_invalid','PDF miter limit must be at least one')
                state['miter_limit'] = values[0]
            elif op in (b'G',b'RG',b'K'): state['stroke'] = _numbers(args)
            elif op in (b'g',b'rg',b'k'): state['fill'] = _numbers(args)
            elif op == b'd':
                state['dash'], phase = _numbers(args[0]), _numbers((args[1],))
                state['dash_phase'] = phase[0]
            elif op == b'BDC':
                value = args[1]
                if isinstance(value,str): value = _object(resources.get('/Properties',{})).get(value)
                marked.append(self.layer(value,source) if args[0] == '/OC' else None)
            elif op == b'BMC': marked.append(None)
            elif op == b'EMC':
                if not marked: raise DocumentError('source_invalid', 'Unbalanced PDF marked content')
                marked.pop()
            elif op == b'Do':
                ref = _object(resources.get('/XObject',{})).get(args[0])
                if ref is None:
                    self.diagnostic('pdf_object_unresolved', 'Missing XObject resource', source); continue
                obj = _object(ref)
                if obj.get('/Subtype') == '/Form':
                    key = _ref(ref)
                    if key in ancestors: raise DocumentError('source_invalid', 'Recursive PDF Form cycle')
                    child = deepcopy(state)
                    child['matrix'] = _mul(transform,_matrix(obj.get('/Matrix',[1,0,0,1,0,0])))
                    child['layers'] += [x for x in marked if x]
                    if '/OC' in obj:
                        layer = self.layer(obj['/OC'],source)
                        if layer: child['layers'].append(layer)
                    if '/BBox' in obj: child['clips'].append(ClipPath(_rectangle(obj['/BBox'],child['matrix'])))
                    self.walk(obj,_object(obj.get('/Resources',resources)),source+f'/form:{key}',child,
                              depth+len(stack)+1,(*ancestors,key))
                elif obj.get('/Subtype') == '/Image':
                    self.diagnostic('pdf_embedded_raster', 'Embedded raster retained in original PDF and rendered preview', source)
                else: self.diagnostic('pdf_operator_unsupported', 'Unsupported XObject type', source)
            elif op in (b'BT',b'ET',b'Tf',b'Td',b'TD',b'Tm',b'T*',b'Tj',b'TJ',b"'",b'"',b'Tc',b'Tw',b'Tz',b'TL',b'Tr',b'Ts'):
                if op == b'Tr' and int(args[0]) >= 4:
                    self.diagnostic('pdf_operator_unsupported', 'Text clipping is rendered but not reconstructed as path clips', source)
            elif op not in (b'ri',b'i',b'MP',b'DP',b'BX',b'EX'):
                self.diagnostic('pdf_operator_unsupported', f'Graphics operator {op!r} needs explicit interpretation', source)
            if op in (b'm',b'l',b'c',b'v',b'y',b'h',b're'):
                self.segment_count += 5 if op == b're' else 1
                if self.segment_count > self.limits.max_segments:
                    raise DocumentError('source_limit_exceeded', 'PDF segment count exceeds limit')
        if stack or marked: raise DocumentError('source_invalid', 'Unbalanced PDF content state')
        if path: self.diagnostic('pdf_unpainted_path', 'Unpainted path retained only in original source', prefix)


def _tokens(data, index, limits):
    result = []
    with _PDFIUM_LOCK, pdfium.PdfDocument(data) as document:
        page = document[index]; text = page.get_textpage()
        count = text.count_chars()
        if count > limits.max_text: raise DocumentError('source_limit_exceeded','PDF text count exceeds limit')
        letters, boxes, first = [], [], 0
        def flush():
            if letters:
                box = (min(x[0] for x in boxes),min(x[1] for x in boxes),max(x[2] for x in boxes),max(x[3] for x in boxes))
                result.append(TextToken(''.join(letters),box,f'page:{index}/char:{first}'))
                letters.clear(); boxes.clear()
        for n in range(count):
            value = pdfium.raw.FPDFText_GetUnicode(text,n)
            letter = chr(value) if 0 < value <= 0x10ffff and not 0xd800 <= value <= 0xdfff else '\ufffd'
            if letter.isspace(): flush(); continue
            if not letters: first = n
            letters.append(letter); boxes.append(_numbers(text.get_charbox(n)))
        flush()
    return tuple(result)


def extract_pdf_page(data: bytes, page_index: int, limits: DecodeLimits = DecodeLimits()) -> PageEvidence:
    reader = _reader(data,limits)
    if type(page_index) is not int or not 0 <= page_index < len(reader.pages):
        raise DocumentError('page_not_found','Requested PDF page does not exist')
    try:
        page = reader.pages[page_index]; info = _info(page,page_index)
        extractor = _Extractor(reader,page,info,limits)
        state = {'matrix':IDENTITY,'width':1.,'stroke':(0.,),'fill':(0.,),'dash':(),
                 'dash_phase':0.,'clips':[ClipPath(_rectangle(info.effective_box))],'layers':[],
                 'line_cap':'butt','line_join':'miter','miter_limit':10.}
        extractor.walk(page.get('/Contents'),_object(page.get('/Resources',{})),
                       f'page:{page_index}/object:{_ref(page)}',state)
        return PageEvidence(info,tuple(extractor.paths),_tokens(data,page_index,limits),
                            tuple(extractor.layers.values()),tuple(extractor.diagnostics))
    except DocumentError: raise
    except Exception as error: raise DocumentError('source_decode_failed',str(error)) from error


def render_pdf_page(data: bytes, page_index: int, scale: float = 1., limits: DecodeLimits = DecodeLimits()) -> RasterFrame:
    document = inspect_pdf(data,limits)
    if type(page_index) is not int or not 0 <= page_index < len(document.pages):
        raise DocumentError('page_not_found','Requested PDF page does not exist')
    if not math.isfinite(scale) or scale <= 0: raise DocumentError('source_invalid','Render scale must be finite and positive')
    info = document.pages[page_index]
    try:
        with _PDFIUM_LOCK, pdfium.PdfDocument(data) as pdf:
            page = pdf[page_index]
            width,height = page.get_size()
            if math.ceil(width*scale)*math.ceil(height*scale) > limits.max_pixels:
                raise DocumentError('source_limit_exceeded','Rendered PDF exceeds pixel limit')
            bitmap = page.render(scale=scale)
            try:
                image = bitmap.to_pil(); out = BytesIO(); image.save(out,format='PNG')
                # Device mapping comes from PDFium's actual integer output dimensions.
                w,h = image.size
                import ctypes
                def device(x,y):
                    dx,dy = ctypes.c_int(),ctypes.c_int()
                    ok = pdfium.raw.FPDF_PageToDevice(page,0,0,w,h,0,x,y,ctypes.byref(dx),ctypes.byref(dy))
                    if not ok: raise DocumentError('source_decode_failed','PDF device transform unavailable')
                    return dx.value,dy.value
                l,b,r,t = page.get_bbox()
                p0,p1,p2 = device(l,b),device(r,b),device(l,t)
                ax,ay = (p1[0]-p0[0])/(r-l),(p1[1]-p0[1])/(r-l)
                bx,by = (p2[0]-p0[0])/(t-b),(p2[1]-p0[1])/(t-b)
                matrix = _numbers((ax,bx,p0[0]-ax*l-bx*b,ay,by,p0[1]-ay*l-by*b,0,0,1))
                return RasterFrame(out.getvalue(),replace(info,source_to_image=matrix))
            finally: bitmap.close()
    except DocumentError: raise
    except Exception as error: raise DocumentError('source_decode_failed',str(error)) from error

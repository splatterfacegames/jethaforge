"""Actual bounded OCR against explicitly verified Tesseract/model resources."""
import csv
import hashlib
from io import BytesIO, StringIO
import json
import math
from pathlib import Path
import re
import subprocess
import tempfile
import numpy as np
from PIL import Image
from .models import Diagnostic, DocumentError, OcrRuntime, OcrResult, RasterFrame, TextToken

ACQUISITION_MANIFEST = Path(__file__).resolve().parent.parent/'runtime-manifest.json'


def _pins():
    """The versioned package resource is authority; cache metadata is only evidence."""
    return json.loads(ACQUISITION_MANIFEST.read_text(encoding='utf-8'))

def _digest(path):
    with path.open('rb') as stream: return hashlib.file_digest(stream,'sha256').hexdigest()


def _inside(root, relative):
    path = (root/relative).resolve()
    if not path.is_relative_to(root):
        raise DocumentError('ocr_runtime_invalid','Runtime resource escapes its root')
    return path


def load_runtime(root: Path) -> OcrRuntime:
    root = root.resolve()
    try:
        pins = _pins()
        selected = pins['runtime']
        expected_models = {language:entry['sha256'] for language,entry in pins['models'].items()}
        record = json.loads((root/'runtime-files.json').read_text(encoding='utf-8'))
        if (record.get('archive_sha256') != pins['tesseract']['sha256']
            or record.get('executable') != selected['executable']
            or record.get('tessdata') != selected['tessdata']
            or record.get('files') != selected['files']
            or record.get('models') != expected_models):
            raise DocumentError('ocr_runtime_invalid','Cache identity does not match the selected package acquisition pins')
        files = selected['files']
        verified_resources = {}
        for relative,expected in files.items():
            # Model availability is a per-language capability. Neither missing
            # active models nor unused installer models invalidate core binaries.
            if relative.endswith('.traineddata'): continue
            path = _inside(root,relative)
            if _digest(path) != expected:
                raise DocumentError('ocr_runtime_invalid',f'Runtime resource digest mismatch: {relative}')
            verified_resources[relative] = expected
        executable = _inside(root,record['executable'])
        tessdata = _inside(root,record['tessdata'])
        if record['executable'] not in files:
            raise DocumentError('ocr_runtime_invalid','Executable lacks a pinned digest')
        available,unavailable = [],[]
        for language,expected in expected_models.items():
            if not re.fullmatch(r'[A-Za-z0-9_]+',language):
                raise DocumentError('ocr_runtime_invalid','Invalid model name')
            try:
                actual = _digest(tessdata/f'{language}.traineddata')
            except FileNotFoundError:
                unavailable.append((language,'missing')); continue
            except OSError:
                unavailable.append((language,'unreadable')); continue
            if actual != expected:
                unavailable.append((language,'digest_mismatch')); continue
            available.append((language,expected))
            verified_resources[f'{selected["tessdata"]}/{language}.traineddata'] = expected
        return OcrRuntime(executable,tessdata,files[record['executable']],
                          tuple(available),tuple(verified_resources.items()),tuple(unavailable))
    except DocumentError: raise
    except Exception as error: raise DocumentError('ocr_engine_unavailable',str(error)) from error


def recognize_text(image: RasterFrame, runtime: OcrRuntime, language: str = 'eng',
                   psm: int = 6, timeout_s: float = 60.0) -> OcrResult:
    names = language.split('+')
    models = dict(runtime.model_sha256)
    if not names or any(not re.fullmatch(r'[A-Za-z0-9_]+',name) or name not in models for name in names):
        raise DocumentError('ocr_language_unavailable','Requested OCR language/model is not in the verified runtime')
    if type(psm) is not int or not 3 <= psm <= 13:
        raise DocumentError('ocr_configuration_invalid','Text recognition PSM must be 3..13')
    if not math.isfinite(timeout_s) or not 0 < timeout_s <= 300:
        raise DocumentError('ocr_configuration_invalid','OCR timeout must be positive and at most 300 seconds')
    try:
        pins = _pins()
        selected = pins['runtime']
        expected_models = {name:entry['sha256'] for name,entry in pins['models'].items()}
        if (runtime.engine_sha256 != selected['files'][selected['executable']]
            or any(expected_models.get(name) != digest for name,digest in models.items())):
            raise DocumentError('ocr_runtime_invalid','OCR runtime identity differs from the selected package pins')
        executable = runtime.executable.resolve()
        runtime_root = executable
        for _ in Path(selected['executable']).parts: runtime_root = runtime_root.parent
        if (executable != _inside(runtime_root,selected['executable'])
            or runtime.tessdata.resolve() != _inside(runtime_root,selected['tessdata'])):
            raise DocumentError('ocr_runtime_invalid','OCR runtime paths differ from the selected package layout')
        # OcrRuntime is a public numerical record, not an authorization token.
        # Recheck all core resources and current language capabilities at use.
        verified = load_runtime(runtime_root)
        if any(name not in dict(verified.model_sha256) for name in names):
            raise DocumentError('ocr_language_unavailable','Requested OCR model is currently unavailable')
        runtime = verified
        with Image.open(BytesIO(image.png)) as decoded:
            width,height = decoded.size
            if width*height > 100_000_000: raise DocumentError('source_limit_exceeded','OCR pixel limit exceeded')
        inverse = np.linalg.inv(np.array(image.page.source_to_image,dtype=float).reshape(3,3))
        if not np.isfinite(inverse).all(): raise ValueError('Invalid image/source transform')
        with tempfile.TemporaryDirectory(prefix='tools-frontend-ocr-') as directory:
            root = Path(directory); source = root/'input.png'; output = root/'result'
            source.write_bytes(image.png)
            command = [str(runtime.executable),str(source),str(output),'--tessdata-dir',str(runtime.tessdata),
                       '-l',language,'--psm',str(psm),'tsv','hocr']
            result = subprocess.run(command,capture_output=True,timeout=timeout_s,check=False)
            if result.returncode:
                raise DocumentError('ocr_execution_failed',result.stderr[:8192].decode('utf-8',errors='replace'))
            tsv_path,hocr_path = output.with_suffix('.tsv'),output.with_suffix('.hocr')
            if any(path.stat().st_size > 64*1024*1024 for path in (tsv_path,hocr_path)):
                raise DocumentError('source_limit_exceeded','OCR output exceeds 64 MiB')
            tsv,hocr = tsv_path.read_bytes(),hocr_path.read_bytes()
            tokens = []
            for index,row in enumerate(csv.DictReader(StringIO(tsv.decode('utf-8-sig')),delimiter='\t',quoting=csv.QUOTE_NONE)):
                if row['level'] != '5' or not row['text']: continue
                x,y,w,h = (int(row[key]) for key in ('left','top','width','height'))
                score = float(row['conf'])
                if not (0 <= x < x+w <= width and 0 <= y < y+h <= height and math.isfinite(score)):
                    raise DocumentError('ocr_output_invalid','OCR token geometry or confidence is invalid')
                corners = inverse @ np.array([[x,x+w,x+w,x],[y,y,y+h,y+h],[1,1,1,1]],dtype=float)
                corners = corners[:2]/corners[2]
                if not np.isfinite(corners).all(): raise ValueError('Invalid source token transform')
                box = (float(corners[0].min()),float(corners[1].min()),float(corners[0].max()),float(corners[1].max()))
                tokens.append(TextToken(row['text'],box,f'page:{image.page.index}/ocr-token:{index}',score))
                if len(tokens) > 250_000: raise DocumentError('source_limit_exceeded','OCR token count exceeds limit')
            version = subprocess.run([str(runtime.executable),'--version'],capture_output=True,timeout=10,check=True)
            producer = (version.stdout or version.stderr).decode('utf-8',errors='replace').splitlines()[0]
            notes = (Diagnostic('ocr_score_uncalibrated','Tesseract confidence is an extractor score, not semantic probability',image.page.index),)
            return OcrResult(tuple(tokens),tsv,hocr,producer,notes)
    except subprocess.TimeoutExpired as error:
        raise DocumentError('ocr_timeout','Tesseract did not finish within the attempt time limit') from error
    except DocumentError: raise
    except Exception as error: raise DocumentError('ocr_execution_failed',str(error)) from error

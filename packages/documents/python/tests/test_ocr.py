import os
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from fixtures import ocr_fixture
from tools_frontend_documents.raster import decode_raster
from tools_frontend_documents.models import DocumentError, OcrRuntime
from tools_frontend_documents.ocr import load_runtime, recognize_text
from tools_frontend_documents import ocr
from bootstrap_runtime import bootstrap


class OcrTests(unittest.TestCase):
    def test_self_described_fake_runtime_cannot_establish_trust(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            executable,model = b'not tesseract',b'not a model'
            (root/'fake.exe').write_bytes(executable)
            (root/'eng.traineddata').write_bytes(model)
            files = {'fake.exe':hashlib.sha256(executable).hexdigest(),
                     'eng.traineddata':hashlib.sha256(model).hexdigest()}
            record = {'files':files,'executable':'fake.exe','tessdata':'.',
                      'models':{'eng':files['eng.traineddata']}}
            (root/'runtime-files.json').write_text(json.dumps(record))
            with self.assertRaises(DocumentError) as caught:
                bootstrap(root,Path('unused'),verify=True)
            self.assertEqual(caught.exception.code,'ocr_runtime_invalid')

    def test_constructed_runtime_cannot_bypass_selected_engine_pin(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            executable,model = b'not tesseract',b'not a model'
            (root/'fake.exe').write_bytes(executable)
            (root/'eng.traineddata').write_bytes(model)
            runtime = OcrRuntime(root/'fake.exe',root,hashlib.sha256(executable).hexdigest(),
                                 (('eng',hashlib.sha256(model).hexdigest()),))
            with patch.object(ocr.subprocess,'run') as spawn:
                with self.assertRaises(DocumentError) as caught:
                    recognize_text(decode_raster(ocr_fixture()),runtime)
                self.assertEqual(caught.exception.code,'ocr_runtime_invalid')
                spawn.assert_not_called()

    def test_missing_optional_model_preserves_available_english(self):
        root = Path(os.environ['DOCUMENT_TEST_RUNTIME'])
        original_digest = ocr._digest
        def missing_osd(path):
            if path == root/'models'/'osd.traineddata': raise FileNotFoundError(path)
            return original_digest(path)
        with patch.object(ocr,'_digest',missing_osd):
            runtime = load_runtime(root)
            self.assertIn('eng',dict(runtime.model_sha256))
            self.assertNotIn('osd',dict(runtime.model_sha256))
            self.assertIn(('osd','missing'),runtime.unavailable_models)
            result = recognize_text(decode_raster(ocr_fixture()),runtime)
            self.assertIn('ATELIER',' '.join(t.text for t in result.tokens))
            with self.assertRaises(DocumentError) as caught:
                recognize_text(decode_raster(ocr_fixture()),runtime,language='osd')
            self.assertEqual(caught.exception.code,'ocr_language_unavailable')
    def test_actual_ocr_and_boxes(self):
        root = Path(os.environ['DOCUMENT_TEST_RUNTIME'])
        runtime = load_runtime(root)
        image = decode_raster(ocr_fixture())
        result = recognize_text(image, runtime)
        text = ' '.join(t.text for t in result.tokens)
        self.assertIn('ATELIER SIZE 12', text)
        self.assertIn('CHEST 110 CM', text)
        self.assertIn('tesseract v5.5.3', result.producer)
        self.assertIn(b'conf', result.tsv)
        self.assertIn(b'ocr_page', result.hocr)
        for token in result.tokens:
            x0,y0,x1,y1 = token.box
            self.assertTrue(0 <= x0 < x1 <= 1000)
            self.assertTrue(0 <= y0 < y1 <= 200)
            self.assertIsNotNone(token.confidence)

    def test_language_and_config_limits(self):
        runtime = load_runtime(Path(os.environ['DOCUMENT_TEST_RUNTIME']))
        image = decode_raster(ocr_fixture())
        with self.assertRaises(DocumentError) as caught:
            recognize_text(image, runtime, language='../../bad')
        self.assertEqual(caught.exception.code, 'ocr_language_unavailable')
        with self.assertRaises(DocumentError): recognize_text(image, runtime, psm=99)

    def test_runtime_and_model_digest_fail_before_execution(self):
        runtime = load_runtime(Path(os.environ['DOCUMENT_TEST_RUNTIME']))
        image = decode_raster(ocr_fixture())
        for altered in (replace(runtime,engine_sha256='0'*64),
                        replace(runtime,model_sha256=(('eng','0'*64),))):
            with self.assertRaises(DocumentError) as caught:
                recognize_text(image,altered)
            self.assertEqual(caught.exception.code,'ocr_runtime_invalid')

    def test_runtime_rejects_path_escape_and_changed_resource(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            data = b'original'
            (root/'dependency.dll').write_bytes(data)
            record = {'files':{'dependency.dll':hashlib.sha256(data).hexdigest()},
                      'models':{},'executable':'dependency.dll','tessdata':'.'}
            (root/'runtime-files.json').write_text(json.dumps(record))
            (root/'dependency.dll').write_bytes(b'changed')
            with self.assertRaises(DocumentError) as caught: load_runtime(root)
            self.assertEqual(caught.exception.code,'ocr_runtime_invalid')
            record['files'] = {'../outside.dll':'0'*64}
            (root/'runtime-files.json').write_text(json.dumps(record))
            with self.assertRaises(DocumentError) as caught: load_runtime(root)
            self.assertEqual(caught.exception.code,'ocr_runtime_invalid')


if __name__ == '__main__': unittest.main()

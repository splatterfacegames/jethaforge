import hashlib
from io import BytesIO
import unittest
from PIL import Image
from fixtures import raster_fixture, pdf_fixture, minimal_pdf, palette_alpha_png
from tools_frontend_documents.models import DecodeLimits, DocumentError
from tools_frontend_documents.raster import inspect_raster, decode_raster
from tools_frontend_documents.pdf import inspect_pdf, extract_pdf_page, render_pdf_page


class RasterTests(unittest.TestCase):
    def test_palette_transparency_survives_preview(self):
        for transparency,duplicate_colors in ((0,False),(bytes([0,128]),False),(bytes([0,255]),True)):
            with self.subTest(transparency=transparency,duplicate_colors=duplicate_colors):
                original = palette_alpha_png(transparency,duplicate_colors)
                with Image.open(BytesIO(original)) as before, Image.open(BytesIO(decode_raster(original).png)) as after:
                    self.assertEqual(after.convert('RGBA').tobytes(),before.convert('RGBA').tobytes())
    def test_orientation_and_original_digest(self):
        data = raster_fixture(6)
        doc = inspect_raster(data)
        frame = decode_raster(data)
        self.assertEqual(doc.sha256, hashlib.sha256(data).hexdigest())
        self.assertEqual((doc.pages[0].width, doc.pages[0].height), (120, 80))
        with Image.open(BytesIO(frame.png)) as image:
            self.assertEqual(image.size, (80, 120))
            self.assertEqual(image.getpixel((65, 15)), (255, 0, 0))
        self.assertEqual(frame.page.source_to_image, (0., -1., 80., 1., 0., 0., 0., 0., 1.))
        self.assertAlmostEqual(doc.pages[0].dpi[0], 300, delta=.02)
        self.assertAlmostEqual(doc.pages[0].dpi[1], 280, delta=.02)

    def test_mirror_and_multipage(self):
        frame = decode_raster(raster_fixture(2))
        with Image.open(BytesIO(frame.png)) as image:
            self.assertEqual(image.getpixel((105, 15)), (255, 0, 0))
        data = raster_fixture(multipage=True)
        self.assertEqual(len(inspect_raster(data).pages), 2)
        with Image.open(BytesIO(decode_raster(data, 1).png)) as image:
            self.assertEqual(image.size, (60, 40))
            self.assertEqual(image.getpixel((0, 0)), (0, 0, 255))

    def test_limits_and_invalid_input(self):
        with self.assertRaises(DocumentError) as caught:
            inspect_raster(raster_fixture(), DecodeLimits(max_pixels=10))
        self.assertEqual(caught.exception.code, 'source_limit_exceeded')
        with self.assertRaises(DocumentError): decode_raster(b'not an image')
        with self.assertRaises(DocumentError): decode_raster(raster_fixture(), 9)

    def test_all_exif_orientations_and_photo_formats(self):
        for format in ('PNG','JPEG','TIFF','WEBP'):
            for orientation in range(1,9):
                with self.subTest(format=format,orientation=orientation):
                    data = raster_fixture(orientation,format=format)
                    frame = decode_raster(data)
                    self.assertEqual((frame.page.width,frame.page.height),(120,80))
                    matrix = frame.page.source_to_image
                    x = int(matrix[0]*15.5+matrix[1]*15.5+matrix[2])
                    y = int(matrix[3]*15.5+matrix[4]*15.5+matrix[5])
                    with Image.open(BytesIO(frame.png)) as image:
                        self.assertEqual(image.size, (80,120) if orientation >= 5 else (120,80))
                        red,green,blue = image.convert('RGB').getpixel((x,y))
                        self.assertGreater(red,180)
                        self.assertLess(green,70)
                        self.assertLess(blue,70)
        self.assertEqual(inspect_raster(raster_fixture(format='BMP')).media_type,'image/bmp')


class PdfTests(unittest.TestCase):
    def test_effective_clip_intersects_media_and_declared_crop(self):
        data = minimal_pdf(b'-30 20 m -10 20 l S',(-50,-50,150,150))
        result = extract_pdf_page(data,0)
        self.assertEqual(result.page.crop_box,(-50.,-50.,150.,150.))
        self.assertEqual(result.page.media_box,(0.,0.,100.,100.))
        self.assertEqual(result.page.effective_box,(0.,0.,100.,100.))
        self.assertEqual(result.paths[0].clips[0].segments[0].points,((0.,0.),))
        self.assertEqual(result.paths[0].clips[0].segments[2].points,((100.,100.),))
        frame = render_pdf_page(data,0)
        with Image.open(BytesIO(frame.png)) as image: self.assertEqual(image.size,(100,100))
        self.assertEqual(frame.page.effective_box,result.page.effective_box)

    def test_stroke_style_is_preserved_across_push_pop(self):
        content = (b'1 J 2 j 17 M 1 1 m 10 10 l S '
                   b'q 2 J 1 j 4 M 2 2 m 11 11 l S Q '
                   b'3 3 m 12 12 l S')
        result = extract_pdf_page(minimal_pdf(content),0)
        styles = [(p.line_cap,p.line_join,p.miter_limit) for p in result.paths]
        self.assertEqual(styles,[('round','bevel',17.),('square','round',4.),('round','bevel',17.)])
        self.assertFalse(result.diagnostics)

    def test_graphics_state_depth_is_bounded(self):
        content = b'q '*40+b'1 1 m 10 10 l S '+b'Q '*40
        with self.assertRaises(DocumentError) as caught:
            extract_pdf_page(minimal_pdf(content),0,DecodeLimits(max_depth=1))
        self.assertEqual(caught.exception.code,'source_limit_exceeded')

    def test_implicit_path_closure_consumes_segment_budget(self):
        with self.assertRaises(DocumentError) as caught:
            extract_pdf_page(minimal_pdf(b'0 0 m s'),0,DecodeLimits(max_segments=1))
        self.assertEqual(caught.exception.code,'source_limit_exceeded')
    def test_metadata_layers_forms_clipping_and_text(self):
        data = pdf_fixture()
        doc = inspect_pdf(data)
        self.assertEqual(doc.sha256, hashlib.sha256(data).hexdigest())
        self.assertEqual(len(doc.pages), 2)
        page = extract_pdf_page(data, 0)
        self.assertEqual(page.page.user_unit, 2)
        self.assertEqual(page.page.rotation, 90)
        self.assertEqual(page.page.crop_box, (10., 20., 180., 280.))
        self.assertEqual(len(page.paths), 4)
        square = page.paths[0]
        self.assertEqual(square.segments[0].points, ((10., 20.),))
        self.assertEqual(square.segments[1].points, ((46., 20.),))
        self.assertAlmostEqual(36 * page.page.metres_per_unit, .0254, delta=1e-12)
        layer = next(x for x in page.layers if x.name == 'SIZE 12')
        self.assertFalse(layer.visible)
        self.assertEqual(square.layer_refs, (layer.ref,))
        self.assertEqual(len(page.paths[1].clips), 2)  # page crop plus authored clip
        self.assertEqual(page.paths[2].segments[0].points, ((35., 47.),))
        self.assertEqual(page.paths[2].segments[1].points, ((55., 47.),))
        self.assertEqual(page.paths[3].segments[0].points, ((95., 47.),))
        self.assertNotEqual(page.paths[2].source_ref, page.paths[3].source_ref)
        self.assertIn('ATELIER', ''.join(t.text for t in page.tokens))
        self.assertEqual(hashlib.sha256(data).hexdigest(), doc.sha256)

    def test_render_transform_and_unknown_operator(self):
        data = pdf_fixture(unknown=True)
        page = extract_pdf_page(data, 0)
        self.assertTrue(any(d.code == 'pdf_operator_unsupported' and d.source_ref for d in page.diagnostics))
        frame = render_pdf_page(data, 0, scale=2)
        with Image.open(BytesIO(frame.png)) as image:
            self.assertEqual(image.size, (520, 340))
        # Cropped, 90-degree rotation: (10,20) -> image top-left.
        self.assertEqual(frame.page.source_to_image, (0., 2., -40., 2., 0., -20., 0., 0., 1.))

    def test_pdf_limits(self):
        with self.assertRaises(DocumentError): inspect_pdf(b'invalid')
        with self.assertRaises(DocumentError): inspect_pdf(pdf_fixture(), DecodeLimits(max_pages=1))
        with self.assertRaises(DocumentError): render_pdf_page(pdf_fixture(), 0, scale=1e8)
        with self.assertRaises(DocumentError): extract_pdf_page(pdf_fixture(), -1)

    def test_membership_and_inherited_page_state(self):
        page = extract_pdf_page(pdf_fixture(membership=True,inherited=True),0)
        self.assertEqual(page.page.crop_box,(10.,20.,180.,280.))
        self.assertEqual(page.page.rotation,90)
        layer = next(l for l in page.layers if l.ref in page.paths[0].layer_refs)
        self.assertIsNone(layer.visible)
        self.assertIn('/AnyOn',layer.membership)
        self.assertIn('/Not',layer.membership)
        self.assertEqual(len(page.paths),4)

    def test_pdf_rotations_map_crop_corners(self):
        expected = {0: ((170,260),(1.,0.,-10.,0.,-1.,280.,0.,0.,1.)),
                    90: ((260,170),(0.,1.,-20.,1.,0.,-10.,0.,0.,1.)),
                    180: ((170,260),(-1.,0.,180.,0.,1.,-20.,0.,0.,1.)),
                    270: ((260,170),(0.,-1.,280.,-1.,0.,180.,0.,0.,1.))}
        for rotation,(size,matrix) in expected.items():
            with self.subTest(rotation=rotation):
                frame = render_pdf_page(pdf_fixture(rotation=rotation),0)
                self.assertEqual(frame.page.source_to_image,matrix)
                with Image.open(BytesIO(frame.png)) as image: self.assertEqual(image.size,size)


if __name__ == '__main__': unittest.main()

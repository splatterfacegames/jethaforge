"""Original analytic documents. No extraction implementation is imported here."""
from io import BytesIO
from PIL import Image, ImageDraw, ImageFont
from pypdf import PdfWriter
from pypdf.generic import (
    NameObject as N, NumberObject as Num, FloatObject as F, TextStringObject as T,
    DictionaryObject as D, ArrayObject as A, DecodedStreamObject,
)


def raster_fixture(orientation=1, multipage=False, format='PNG'):
    image = Image.new('RGB', (120, 80), 'white')
    ImageDraw.Draw(image).rectangle((5, 5, 24, 24), fill='red')
    exif = Image.Exif(); exif[274] = orientation
    out = BytesIO()
    if multipage:
        image.save(out, format='TIFF', save_all=True,
                   append_images=[Image.new('RGB', (60, 40), 'blue')], dpi=(300, 280))
    else:
        image.save(out, format=format, exif=exif, dpi=(300, 280))
    return out.getvalue()


def pdf_fixture(unknown=False, membership=False, inherited=False, rotation=90):
    writer = PdfWriter()
    page = writer.add_blank_page(200, 300)
    page[N('/UserUnit')] = Num(2)
    page[N('/Rotate')] = Num(rotation)
    page[N('/CropBox')] = A([Num(n) for n in (10, 20, 180, 280)])
    ocg = writer._add_object(D({N('/Type'): N('/OCG'), N('/Name'): T('SIZE 12')}))
    writer._root_object[N('/OCProperties')] = D({
        N('/OCGs'): A([ocg]), N('/D'): D({N('/OFF'): A([ocg]), N('/Order'): A([ocg])})})
    font = writer._add_object(D({N('/Type'):N('/Font'), N('/Subtype'):N('/Type1'), N('/BaseFont'):N('/Helvetica')}))
    form = DecodedStreamObject()
    form.update({N('/Type'):N('/XObject'), N('/Subtype'):N('/Form'),
                 N('/BBox'):A([Num(n) for n in (0, 0, 20, 20)]),
                 N('/Matrix'):A([Num(n) for n in (2, 0, 0, 2, 5, 7)]), N('/Resources'):D()})
    form.set_data(b'0 0 m 10 0 l S')
    form_ref = writer._add_object(form)
    page[N('/Resources')] = D({N('/Properties'):D({N('/Size'):ocg}),
                               N('/Font'):D({N('/F1'):font}), N('/XObject'):D({N('/F0'):form_ref})})
    if membership:
        ocmd = writer._add_object(D({N('/Type'):N('/OCMD'),N('/OCGs'):A([ocg]),
                                     N('/P'):N('/AnyOn'),N('/VE'):A([N('/Not'),ocg])}))
        page['/Resources']['/Properties'][N('/Size')] = ocmd
    stream = DecodedStreamObject()
    content = (b'q 1 0 0 1 10 20 cm /OC /Size BDC 0 0 m 36 0 l 36 36 l 0 36 l h S EMC Q '
               b'q 20 30 15 15 re W n 0 30 m 80 30 l S Q '
               b'q 1 0 0 1 30 40 cm /F0 Do Q q 1 0 0 1 90 40 cm /F0 Do Q '
               b'BT /F1 12 Tf 30 150 Td (ATELIER SIZE 12) Tj ET ')
    if unknown: content += b'ZZ '
    stream.set_data(content)
    page[N('/Contents')] = writer._add_object(stream)
    writer.add_blank_page(72, 72)
    if inherited:
        parent = page['/Parent']
        for key in ('/CropBox','/Rotate','/Resources'):
            parent[N(key)] = page[N(key)]
            del page[N(key)]
    out = BytesIO(); writer.write(out)
    return out.getvalue()


def ocr_fixture():
    image = Image.new('RGB', (1000, 200), 'white')
    draw = ImageDraw.Draw(image)
    draw.text((30, 30), 'ATELIER SIZE 12', fill='black', font=ImageFont.load_default(size=56))
    draw.text((30, 110), 'CHEST 110 CM', fill='black', font=ImageFont.load_default(size=42))
    out = BytesIO(); image.save(out, format='PNG')
    return out.getvalue()


def minimal_pdf(content, crop=None):
    writer = PdfWriter()
    page = writer.add_blank_page(100,100)
    if crop is not None: page[N('/CropBox')] = A([F(n) for n in crop])
    stream = DecodedStreamObject(); stream.set_data(content)
    page[N('/Contents')] = writer._add_object(stream)
    out = BytesIO(); writer.write(out)
    return out.getvalue()


def palette_alpha_png(transparency=0, duplicate_colors=False):
    image = Image.new('P',(2,2),0)
    colors = [255,0,0,255,0,0] if duplicate_colors else [0,255,0,255,0,0]
    image.putpalette(colors+[0,0,0]*254)
    image.putpixel((1,1),1)
    out = BytesIO(); image.save(out,format='PNG',transparency=transparency)
    return out.getvalue()

# Independent document decoder and OCR review

Reviewed and independently rechecked 2026-09-06 by `/root/blender_games/eu_sewing`, at the coordinator's request. **Final disposition: R1–R6 are resolved in the frozen implementation identified below; no remaining demonstrated material finding within this initial numerical decoder/OCR slice.** The final suite passed all 21 tests, including actual OCR. Full workflow and runtime-packaging limitations remain explicitly open.

The original findings and baseline evidence are preserved below. The final re-review section at the end supersedes the original pending dispositions and records the specific changed files and independent checks.

Scope: all ten implementation, manifest and test files under `packages/documents/python`, the initial decoder/OCR work orders in Atelier's `docs/superpowers/plans/2026-09-06-pattern-digitization.md`, and the implementer's `docs/implementation/reports/documents.md`. Worker/jobs, UI, calibration, reconstruction and garment policy were excluded. No implementation files were changed, no commits were made, and no agents were spawned for this review.

At the initial review, the supplied suite passed, including actual OCR. Five material issues were independently reproduced, and a further missing-model availability requirement was open. The following findings record that original evidence; their final dispositions are recorded after the baseline source hashes.

## Findings

### R1 — Preserve PNG palette/color-key transparency (P2)

Location: `packages/documents/python/tools_frontend_documents/raster.py:90`.

The PNG derivative selects RGBA only when `getbands()` includes `A`. Palette PNGs and RGB PNGs can instead carry transparency in `image.info['transparency']`. Converting those to RGB makes formerly transparent pixels opaque, changing the source evidence presented to OCR and later tracing.

Independent reproduction of the original conversion expression: create a 2x1 palette image with a green index 0, red index 1, and PNG transparency table `bytes([0,128])`. The original RGBA pixels are `[(0,255,0,0),(255,0,0,128)]`; the derivative is RGB with no transparency metadata and converts to `[(0,255,0,255),(255,0,0,255)]`. A second case uses identical red RGB values for palette indices 0 and 1, with alphas `[0,255]`; the original conversion collapses their distinct alpha values to `[0,0]`. Expected: preserve both pixel alphas. The all-orientations tests use RGB images without transparency and do not cover this.

Correction to the initial interim probe: a single transparent palette index with distinct RGB colors is preserved by Pillow's RGB color-key metadata. Merely seeing RGB mode or a three-component pixel does not demonstrate opacity. The implementer identified that issue; the reviewer then independently confirmed the two actual failures above. Since the implementer had already changed `raster.py`, these final baseline probes directly replayed the exact original `ImageOps.exif_transpose` / conditional `convert` / PNG-save expression recorded in the reviewed hash.

### R2 — Native initial clipping must include the MediaBox (P2)

Location: `packages/documents/python/tools_frontend_documents/pdf.py:263`–`264`.

The initial native clip is just the declared CropBox. When the CropBox extends outside the MediaBox, this represents a larger visible area than PDFium renders. Retaining raw paths outside the view is correct, but their clipping provenance must identify that they are excluded.

Independent reproduction: a page with MediaBox `(0,0,100,100)`, CropBox `(-50,-50,150,150)`, and path `-30 20 m -10 20 l S`. Native evidence retains only the `(-50,-50,150,150)` clip, which contains the path. PDFium independently reports effective bounding box `(0,0,100,100)` and canvas size `(100,100)`, excluding the entire path. Expected: preserve the original declared boxes and include their effective intersection in clip constraints. Existing tests place the CropBox wholly inside the MediaBox.

### R3 — Do not silently discard cap/join/miter stroke state (P2)

Locations: `packages/documents/python/tools_frontend_documents/pdf.py:224`; `packages/documents/python/tools_frontend_documents/models.py:71`–`82`.

`J`, `j` and `M` are explicitly exempted from unsupported-operator diagnostics, but their values are neither interpreted nor retained in `VectorPath`. A caller receives an apparently supported stroke with incomplete style. These values affect endpoints, corners and the relation between a stroke center and its visible edge.

Independent reproduction: content `1 J 2 j 17 M 1 1 m 10 10 l S` yields one path, an empty diagnostics tuple, and no cap/join/miter values. Expected: retain those values with graphics-state save/restore behavior, or emit a source-local unsupported finding until implemented. The existing fixture exercises width/color/dashes only indirectly and has no cap/join/miter assertion.

### R4 — Bound graphics-state growth and count emitted closures (P1)

Locations: `packages/documents/python/tools_frontend_documents/pdf.py:141`–`151`, `175`–`176`, `226`–`229`; `packages/documents/python/tools_frontend_documents/models.py:15`–`21`.

`max_depth` only bounds Form recursion. Every `q` deep-copies the complete state, including all clip paths, onto an otherwise unbounded stack. Small streams with many saved graphics states can amplify retained clipping state without exhausting the path-segment cap. External worker memory isolation is separately deferred, but that does not make the current in-process allocation bounded.

Independent reproduction: 40 `q` operators, one line and 40 `Q` operators succeed with `DecodeLimits(max_depth=1)`. Expected: refuse excessive graphics-stack depth with `source_limit_exceeded` before appending another deep copy (or expose a distinct configurable stack limit). A second independent probe, `0 0 m s` with `max_segments=1`, returns two path segments: implicit close operators from `s`/`b`/`b*` are not counted. Expected: the emitted-path accounting must include implicit closures. No large-memory exhaustion experiment was run.

The report correctly discloses that decoder expansion is not a hard isolation boundary. Cumulative expanded evidence, operation/diagnostic growth and decompression allocation remain qualification work; the two probes above are concrete accounting/guard gaps within the current API.

### R5 — Bind runtime verification to the selected acquisition pins (P1)

Locations: `packages/documents/python/bootstrap_runtime.py:43`–`47`; `packages/documents/python/tools_frontend_documents/ocr.py:27`–`46`.

Both `--verify` and reuse of an existing cache trust `runtime-files.json` as the complete source of expected executable/model hashes. They do not compare the record with the checked-in acquisition manifest or an independently trusted extracted-resource inventory. `archive_sha256` is not checked. This verifies consistency with a self-described directory, not identity as the selected Tesseract/model runtime.

Independent reproduction: a temporary directory containing `fake.exe = b'not tesseract'`, `eng.traineddata = b'not a model'`, and their freshly calculated hashes in `runtime-files.json` is accepted by `bootstrap(root, Path('unused-7z'), verify=True)`. Nothing was executed. Expected: the verification path rejects a runtime that has no trusted binding to the selected engine/model resources.

The implementer explicitly calls this record trusted local build metadata; this is not a claim that an attacker who already controls the trusted build environment can be excluded by hashes. It is a mismatch between the advertised pinned-runtime verification boundary and what the public cache-resolution API actually verifies. An immutable trusted inventory, checked-in extracted digests, or equivalent binding must supply that trust. Rechecking only the self-described hashes cannot supply it. The existing negative tests alter expected fields or file bytes while leaving the counterpart unchanged, so they do not detect replacement of the inventory and payload together.

### R6 — Missing optional models disable otherwise available English (P2)

Location: `packages/documents/python/tools_frontend_documents/ocr.py:32`–`44`.

The plan's Task 1 requires a deliberately missing language model to make only that language unavailable while English continues working. `load_runtime` requires every file and every model in the inventory before returning any runtime. A missing OSD or future optional-language file therefore returns `ocr_engine_unavailable` even when the executable, DLLs and English model are intact.

Independent controlled fault injection: wrapped `_digest` so it raises `FileNotFoundError` only for `D:/codex-build/atelier-documents-runtime/v1/models/osd.traineddata`, leaving all other real digest reads unchanged. `load_runtime` returned `DocumentError(code='ocr_engine_unavailable')`. This simulates a missing file; no runtime files were removed or altered. Expected: resolve the valid core runtime and English capability, with an explicit unavailable-model result for OSD. Corrupt required core binaries must still fail the runtime. The present language test only requests an invalid/unlisted name; it does not test partial model availability.

## Independent verification

Working directory: `D:/codex-workspaces/tools-frontend-stack/garment-kernel`.

```powershell
$env:PYTHONPATH='packages/documents/python'
$env:DOCUMENT_TEST_RUNTIME='D:/codex-build/atelier-documents-runtime/v1'
python -m unittest discover -s packages/documents/python/tests -v
```

Observed: **13 tests passed, no skips, 1.931 seconds**. A prior independent decoder-only run passed all nine decoder tests. The test process used `C:/Program Files/Python311/python.exe` with Pillow 12.2.0, pypdf 6.14.2, pypdfium2 5.12.0 and NumPy 2.4.3. This was the installed development interpreter, not an isolated packaged Python qualification.

A further independent actual OCR invocation returned producer `tesseract v5.5.3.20260724` and the following literal tokens:

| Token | Original-source box | Raw Tesseract score |
| --- | --- | --- |
| ATELIER | `(32,45,248,86)` | 96.066269 |
| SIZE | `(264,45,375,86)` | 96.550438 |
| 12 | `(395,45,449,85)` | 95.808372 |
| CHEST | `(32,121,154,151)` | 96.104370 |
| 110 | `(180,122,244,151)` | 54.246502 |
| CM | `(256,121,316,151)` | 54.246502 |

The runtime loader independently read executable SHA-256 `c66f0f12ed76f6aa455dac97684bbc86756d6a732380bee09122454cfda3f420`, English model `7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2`, and OSD model `9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff`. Thus OCR is real, and the observed runtime matches the documented pins; R5 concerns general verification of an arbitrary/reused cache, not substitution in this observed run.

Numerical handling verified within the existing fixtures: source `/UserUnit=2` conversion gives 0.0254 m for a 36-unit edge; native transformed coordinates and repeated Form occurrences are retained; all four PDF rotations and 32 raster EXIF/format combinations pass; TIFF original dimensions and the two-frame fixture pass. Raster DPI remains metadata with no fabricated metres-per-pixel. PDF unit conversion is not represented as independent capture qualification. Native PDF confidence remains absent, and OCR emits an explicit uncalibrated-score diagnostic.

## Reproduction snippets for R1–R5

With the `PYTHONPATH` above, run the following Python code. These create only in-memory documents and a temporary fake runtime; the fake runtime is never executed.

```python
from io import BytesIO
from pathlib import Path
import hashlib, json, tempfile
from PIL import Image
from pypdf import PdfWriter
from pypdf.generic import NameObject as N, NumberObject as V
from pypdf.generic import ArrayObject as A, DecodedStreamObject
import pypdfium2 as pdfium
from tools_frontend_documents.raster import decode_raster
from tools_frontend_documents.pdf import extract_pdf_page
from tools_frontend_documents.models import DecodeLimits
from bootstrap_runtime import bootstrap

im = Image.new('P', (2, 1), 0)
im.putpalette([0,255,0,255,0,0] + [0,0,0] * 254)
im.putpixel((1,0), 1)
buf = BytesIO(); im.save(buf, format='PNG', transparency=bytes([0,128]))
out = Image.open(BytesIO(decode_raster(buf.getvalue()).png))
print('R1', out.mode, list(out.convert('RGBA').getdata()))

def pdf(content, crop=None):
    writer = PdfWriter(); page = writer.add_blank_page(100, 100)
    if crop is not None:
        page[N('/CropBox')] = A([V(x) for x in crop])
    stream = DecodedStreamObject(); stream.set_data(content)
    page[N('/Contents')] = writer._add_object(stream)
    output = BytesIO(); writer.write(output)
    return output.getvalue()

data = pdf(b'-30 20 m -10 20 l S', (-50,-50,150,150))
print('R2 native', extract_pdf_page(data, 0).paths[0].clips)
with pdfium.PdfDocument(data) as doc:
    print('R2 renderer', doc[0].get_bbox())
evidence = extract_pdf_page(pdf(b'1 J 2 j 17 M 1 1 m 10 10 l S'), 0)
print('R3', evidence.paths[0], evidence.diagnostics)
data = pdf(b'q ' * 40 + b'1 1 m 10 10 l S ' + b'Q ' * 40)
print('R4 stack', extract_pdf_page(data, 0, DecodeLimits(max_depth=1)))
evidence = extract_pdf_page(pdf(b'0 0 m s'), 0, DecodeLimits(max_segments=1))
print('R4 segments', len(evidence.paths[0].segments))

with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    (root/'fake.exe').write_bytes(b'not tesseract')
    (root/'eng.traineddata').write_bytes(b'not a model')
    files = {name: hashlib.sha256((root/name).read_bytes()).hexdigest()
             for name in ('fake.exe', 'eng.traineddata')}
    record = {'executable':'fake.exe', 'tessdata':'.', 'files':files,
              'models':{'eng':files['eng.traineddata']}}
    (root/'runtime-files.json').write_text(json.dumps(record))
    print('R5', bootstrap(root, Path('unused-7z'), verify=True))
```

## Disclosed limits and follow-through

These are not evidence that the deliberately excluded full workflow was falsely completed. They remain relevant before the initial results can support layered pattern interpretation or reproducible publication:

- Native text has no OCG/OCMD membership, clipping state or source object/glyph mapping beyond the first PDFium character index. A separate original PDF probe put `HIDDEN SIZE 99` in an OCG whose initial state is off. Extraction returned both the visible and hidden text, the layer correctly had `visible=False`, but no token could be associated with it and diagnostics were empty. The implementer's report expressly discloses missing token-layer membership. Keep that limit visible to consuming APIs; do not infer which size owns those tokens.
- `OcrResult` fields are only `tokens`, `tsv`, `hocr`, `producer`, `diagnostics`. Model digests, selected language/PSM, input digest and image-to-source transform are available to the caller but are not included in the result itself. The artifact/worker adapter must retain them as required by the plan; a producer version string alone is insufficient extraction provenance.
- The current report honestly distinguishes inspected Python versions from a hashed wheel lock and isolated packaged runtime. Neither package acquisition/isolation nor native packaged execution was verified here. OCR symbol alternatives, rotated-label qualification, a separate OSD operation and chart semantics are explicitly unimplemented.
- Some unsupported PDF paint/clipping operations receive source-operator diagnostics, but this does not establish complete visible-region reconstruction. Text replacement characters have no per-character missing-mapping diagnostic. These remain partial evidence, not accepted manufacturing contours.

## Reviewed source identity

The following hashes identify the implementation read and probed before review fixes; the shared checkout was concurrently active, so line numbers above refer to this baseline.

| File under `packages/documents/python` | SHA-256 |
| --- | --- |
| `bootstrap_runtime.py` | `b5f9a59f6dc22feab9f5b85b459f93adfaf363eed390fc5a00329a643b0fdbd4` |
| `runtime-manifest.json` | `7086b798f0c469624c0963b17a1e64a14862612547dd8d63fee838e7c099988c` |
| `tools_frontend_documents/models.py` | `4f16b7924d2c6f729f6d967c6792af36b762f5288583413dffe0276ae190d46e` |
| `tools_frontend_documents/ocr.py` | `bc73fdb7c357f87f5a69ee6cdc9a3a87498d1e44724cfd5fdff054fb52f8ad91` |
| `tools_frontend_documents/pdf.py` | `42dae50d612114b83c760da9d01f4676ae2d0215f736d9a09e8e4e97d6825300` |
| `tools_frontend_documents/raster.py` | `2749ba32952d8b1d722b9449ea8bf29add6b1e82aeb55fc2bee69577e619ab13` |
| `tests/fixtures.py` | `2b7c8fb03e3825d28d095da67795f23356095ddb64397aa00c4be16853da7ca1` |
| `tests/test_documents.py` | `69ad7fa49b29ef6b869f8f4d9f4e89e2f587b5073821ee918e21585a1b3c8a08` |
| `tests/test_ocr.py` | `d5a1355edbfb9d16a04e8017e82ba0db86779d6472ac4386872d2c341632e449` |

The initial review ended with all six findings open. The following independent re-review now records their resolution.

## Final independent re-review, 2026-09-06

The implementer froze the R1–R6 fixes and requested re-review through the coordinator. The reviewer read the changed implementation and regression tests, the authoritative runtime inventory, and the updated `documents.md`. No implementation files were edited and no commits were made during this re-review.

### Findings disposition

| Finding | Final result and independently observed evidence |
| --- | --- |
| R1 transparency | **Resolved.** Recreated all three palette cases independently. The single transparent index preserves RGBA `[(0,255,0,0),(255,0,0,255)]`; the partial-alpha table preserves `[(0,255,0,0),(255,0,0,128)]`; identical RGB entries with different alpha preserve `[(255,0,0,0),(255,0,0,255)]`. The derivative now converts to RGBA whenever alpha bands or transparency metadata are present. |
| R2 initial clipping | **Resolved.** The original off-page line probe retains declared CropBox `(-50,-50,150,150)` while `effective_box` and the native initial clip are `(0,0,100,100)`, matching the independently queried PDFium bounding box. |
| R3 stroke style | **Resolved.** The original style probe plus a saved/restored state yields `[('round','bevel',17),('square','round',4),('round','bevel',17)]` with no unsupported diagnostic. Explicit values are represented in the path records. |
| R4 depth and segment accounting | **Resolved for the demonstrated gaps.** Forty saved graphics states with `max_depth=1` now fail `source_limit_exceeded`. Independently checked all three implicit-close operators `s`, `b`, and `b*`: each fails with `max_segments=1` after a move. The code also carries the combined parent graphics/Form depth into child extraction. This does not qualify the separately disclosed whole-process memory/expansion bounds. |
| R5 runtime identity | **Resolved.** The original self-described fake cache now fails `ocr_runtime_invalid`. A manually constructed fake `OcrRuntime` also fails before any process call. A controlled incorrect digest for a pinned DLL causes `ocr_runtime_invalid`. The checked-in inventory has an independent verified-archive derivation, confirmed below, and use-time resolution rechecks the core resources rather than treating the public record as authorization. |
| R6 optional models | **Resolved.** Fault injection of only the active OSD model's absence produces `unavailable_models` containing `('osd','missing')`, keeps English available, and actual OCR returns `ATELIER SIZE 12 CHEST 110 CM` from image pixels. Requesting OSD yields `ocr_language_unavailable`. No real model files were deleted or changed. |

### Fresh suite and runtime result

Ran again from `D:/codex-workspaces/tools-frontend-stack/garment-kernel`:

```powershell
$env:PYTHONPATH='packages/documents/python'
$env:DOCUMENT_TEST_RUNTIME='D:/codex-build/atelier-documents-runtime/v1'
python -m unittest discover -s packages/documents/python/tests -v
python packages/documents/python/bootstrap_runtime.py --root D:/codex-build/atelier-documents-runtime/v1 --verify
```

Observed: **21 tests passed, no skips, 15.839 seconds**. The verification command then succeeded and printed `D:/codex-build/atelier-documents-runtime/v1/tesseract/tesseract.exe`. The suite performs actual OCR both ordinarily and with injected OSD absence. Separate handwritten reviewer probes repeated R1–R6, all implicit-close operators, the public-record execution rejection, and core-resource corruption rejection; all passed. Actual producer remains `tesseract v5.5.3.20260724`.

### Independent check of the authoritative inventory

The reviewer independently checked the cached installer against the selected byte count **26,573,224** and SHA-256 `bee9e3434bd94fd65387d9be28cd467a41f61b1275383b55b0f59a1331270ae4`, extracted that checksum-verified archive into a fresh temporary directory with 7-Zip, and calculated file hashes from the fresh extraction. Configuration-copy entries were mapped back to the fresh archive's `tessdata/configs` and `tessdata/tessconfigs` resources. Active model bytes were hashed independently and compared with their separately pinned model entries.

Observed: **all 172 authoritative inventory entries matched**. No Tesseract executable or installer was run by this inventory comparison, and neither the source tree nor the existing runtime was modified. Thus the checked-in expected-resource hashes were independently corroborated by the pinned archive and model bytes, beyond accepting the existing runtime inventory's claims. Atomic/immutable publication and changes between verification and process loading remain the disclosed runtime-integrator responsibility.

### Final reviewed file identity

| File under `packages/documents/python` | Final SHA-256 |
| --- | --- |
| `runtime-manifest.json` | `29cd2fa18b920acbae384002a8db221355d8e34ae4547daba3cf646772f4c004` |
| `tools_frontend_documents/models.py` | `b052fd60857f57998e15151d705a59399390b34508ed0733046d80a2752cab12` |
| `tools_frontend_documents/raster.py` | `d82d5c2131f6a36c4744989905746aa0056df3b24613df45fab9837367590dbf` |
| `tools_frontend_documents/pdf.py` | `a047255fb8ff996cfccd8c33b85bbf87ce34b60feee6d44f4b07b9e7c4ab84d4` |
| `tools_frontend_documents/ocr.py` | `902cedc4341a2c04bbdf5555ccbb2199bea6fa28adfe72c70ea8e016b62efeb5` |
| `tests/test_documents.py` | `593046561c68e81e694cd4f429066b317c612da15140112d26505e09dd70a8f3` |
| `tests/test_ocr.py` | `8287700924b89378f108dacf21a2dbedbe3c4540c7c91e5156a79ca0d97a7084` |

### Remaining scope limits

The previously disclosed limits remain: native token-layer/clipping/glyph provenance, complete OCR artifact metadata in the future adapter, expanded-memory/operation supervision, isolated hashed Python packaging, and the unimplemented calibration/reconstruction/UI/worker path. The updated implementation report now explicitly warns that unassociated hidden-layer text cannot establish an active size and that `OcrResult` alone is not complete extraction provenance. No physical capture qualification, full DIG-01/DIG-02 completion, production accuracy, or mannequin-fit claim follows from this review.

Within the agreed initial numerical slice and those stated limits, the six demonstrated findings are closed. This disposition applies to the file hashes above; later source changes require their own verification.

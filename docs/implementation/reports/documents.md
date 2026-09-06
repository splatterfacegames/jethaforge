# Document decoder and OCR foundation

Status: initial shared numerical slice implemented on 6 September 2026; six independently reproduced review findings have implementation fixes and regression evidence recorded below. Independent re-review is pending. This report covers the document code under `packages/documents/python`, not a complete worker runtime or Atelier scan-import workflow. No review approval, native packaging qualification, calibration or reconstruction completion is claimed here.

## Ownership and output

The implementation worktree is `D:\codex-workspaces\tools-frontend-stack\garment-kernel`. No commits or shared root npm/Cargo manifest changes were made by this worker. The numerical APIs are reusable and contain no sewing, size-range, fitting or garment-authority decisions.

| File | Responsibility |
| --- | --- |
| [models.py](../../../packages/documents/python/tools_frontend_documents/models.py) | Frozen in-process evidence records, limits and typed failure codes |
| [raster.py](../../../packages/documents/python/tools_frontend_documents/raster.py) | Raster inspection/decoding, original dimensions, EXIF orientation and recorded coordinate transforms |
| [pdf.py](../../../packages/documents/python/tools_frontend_documents/pdf.py) | Native PDF path/text/layer evidence, page metadata and independent PDFium previews |
| [ocr.py](../../../packages/documents/python/tools_frontend_documents/ocr.py) | Runtime resolution/digest checks and actual Tesseract TSV/hOCR extraction |
| [bootstrap_runtime.py](../../../packages/documents/python/bootstrap_runtime.py) | Pinned OCR resource acquisition and private extraction; no global software installation |
| [runtime-manifest.json](../../../packages/documents/python/runtime-manifest.json) | Upstream OCR package/model locations, byte counts/digests, authoritative extracted resource inventory and inspected Python dependency versions |
| [fixtures.py](../../../packages/documents/python/tests/fixtures.py) | Original analytic PDF/raster/OCR inputs authored before decoder implementation |
| [test_documents.py](../../../packages/documents/python/tests/test_documents.py), [test_ocr.py](../../../packages/documents/python/tests/test_ocr.py) | Numerical, decoding, actual OCR and failure regressions |

`__init__.py` exports `DecodeLimits` and `DocumentError`. Consumers currently import concrete APIs from the named modules below. The records are Python numerical API dataclasses, not an independently serialized protocol. The shared runtime owner supplies generated FlatBuffers framing/bindings; this slice does not implement a JSON worker protocol.

## Reproduction and actual red/green history

Run from the shared worktree. The tests import the source package directly; it has not been published as an independently installable Python distribution.

```powershell
$env:PYTHONPATH='packages/documents/python'
python packages/documents/python/bootstrap_runtime.py --root D:\codex-build\atelier-documents-runtime\v1
$env:DOCUMENT_TEST_RUNTIME='D:\codex-build\atelier-documents-runtime\v1'
python -m unittest discover -s packages/documents/python/tests -v
python packages/documents/python/bootstrap_runtime.py --root D:\codex-build\atelier-documents-runtime\v1 --verify
```

`DOCUMENT_TEST_RUNTIME` is required for the actual OCR tests; missing configuration fails explicitly. Tests do not silently skip OCR or replace it with expected tokens. A different writable cache directory is supported by passing that path to bootstrap and the environment variable. No global Tesseract executable is required. Bootstrap currently requires a Windows 7-Zip executable, defaulting to `C:\Program Files\7-Zip\7z.exe`; supply `--seven-zip PATH` for another installation.

| Observed stage | Actual command / result |
| --- | --- |
| Original fixtures and tests before production package | With `PYTHONPATH=packages/documents/python`, `python -m unittest discover -s packages/documents/python/tests -v` failed with two import errors: `tools_frontend_documents` did not exist. This is the initial red baseline. |
| Raster/PDF initial implementation | `python -m unittest discover -s packages/documents/python/tests -p test_documents.py -v` passed six tests. |
| Real OCR implementation and acquisition | `python packages/documents/python/bootstrap_runtime.py --root D:\codex-build\atelier-documents-runtime\v1` completed with the extracted executable path. The eight-test combined suite passed against that runtime. |
| Extended EXIF/format regression, before fix | The nine-test document suite failed in the new all-orientations case: TIFF orientations 6 and 7 produced out-of-range mapped pixel coordinates, and orientation 8 mapped to white instead of the known red landmark. One failure and two subcase errors were observed. |
| Root-cause evidence | Reading Pillow's TIFF object before and after load showed `.size == (80,120)` for stored dimensions `(120,80)`, while TIFF tags 256/257 remained `(120,80)`. Thus metadata inspection was using an already-oriented size to construct an original-source transform. |
| TIFF fix | `raster._page` now obtains original TIFF dimensions from ImageWidth/ImageLength tags before calculating source transforms. The orientation fixture also asserts retained original dimensions for every case. The combined suite then passed 11 tests. |
| Runtime integrity regressions | Tests for changed executable/model digests, altered cached resources and an escaping manifest path brought the combined suite to 13 passing tests. |
| Baseline worker verification before independent review | The full `python -m unittest discover -s packages/documents/python/tests -v` passed all 13 tests in approximately 2.2 seconds, with no skips. `bootstrap_runtime.py --verify` succeeded. `git diff --check` returned no whitespace errors; unrelated concurrently edited contract files emitted line-ending notices. |

The baseline 13 count includes 32 PNG/JPEG/TIFF/WebP orientation subcases and all four PDF page rotations inside individual tests. It is not a claim of 49 independently counted tests. Initial import errors and the TIFF failures were observed before their implementations/fix; the original integrity assertions tested existing validation without requiring a production change.

### Review regression evidence

The independent baseline and exact reproduction inputs are in [documents-review.md](documents-review.md). Each production fix below followed a new failing regression. The original single transparent palette index with distinct RGB colors actually survived Pillow's color-key conversion; that preliminary review probe was corrected before accepting R1. Partial alpha tables and duplicated palette colors are the confirmed failures.

| Finding | Observed red evidence | Implemented behavior and regression |
| --- | --- | --- |
| R1 palette transparency | The new partial-alpha palette subcase failed pixel-for-pixel RGBA comparison; the original distinct-color single-index case passed. | PNG derivatives use RGBA when either alpha bands or transparency metadata exist. `test_palette_transparency_survives_preview` checks single-index transparency, alpha table `[0,128]`, and identical RGB palette entries with distinct `[0,255]` alphas. |
| R2 effective page clipping | The crop-outside-media fixture failed because `PageInfo.effective_box` was absent; original native clip included the off-page line. | Declared MediaBox/CropBox remain intact; their intersection is separately retained and used for the initial clip. Test independently checks PDFium's `(100,100)` output and exact native intersection corners. A non-intersecting pair is rejected as invalid input. |
| R3 incomplete stroke style | The exact `1 J 2 j 17 M` fixture failed because style fields were absent. | `line_cap`, `line_join`, and `miter_limit` are retained with q/Q save/restore. Test checks `('round','bevel',17)`, a nested `('square','round',4)`, then restoration of the initial values. |
| R4 graphics allocation/accounting | Forty `q` operations with `max_depth=1` incorrectly succeeded. Separately, `0 0 m s` with `max_segments=1` incorrectly succeeded and returned two segments. | The combined Form/graphics-stack depth is checked before another state deep copy. Implicit `s`/`b`/`b*` close segments count against the same emitted-segment budget. Both tests now require `source_limit_exceeded`. |
| R5 self-described cache trust | `test_self_described_fake_runtime_cannot_establish_trust` failed because a fake executable/model plus matching local hash inventory was accepted by `bootstrap(...,verify=True)`. | The package now contains an authoritative inventory from fresh extraction of the pinned official installer. Cache identity and resource bytes are checked against package pins, with selected model capabilities verified separately. The fake cache now fails `ocr_runtime_invalid`. |
| R5 public record bypass | A further direct-call test constructed a fake `OcrRuntime` with matching local hashes. It reached the patched process call and returned `ocr_execution_failed` instead of the required `ocr_runtime_invalid`. | `recognize_text` checks the selected package identity/layout and re-runs core-resource verification before execution. `test_constructed_runtime_cannot_bypass_selected_engine_pin` now asserts `ocr_runtime_invalid` and that no process call occurred. |
| R6 partial model availability | Fault injection raised `FileNotFoundError` only for the real OSD model. The new test errored with `ocr_engine_unavailable`, preventing English use. | Core binaries/configuration remain strict; models resolve separately as available or `missing`, `unreadable`, or `digest_mismatch`. The test verifies actual English recognition while OSD is absent, and an explicit OSD request fails `ocr_language_unavailable`. No real cache files are removed. |

Targeted reproduction uses the same environment as the full suite, for example `python -m unittest discover -s packages/documents/python/tests -p test_documents.py -k implicit_path_closure -v` or `python -m unittest discover -s packages/documents/python/tests -p test_ocr.py -k constructed_runtime -v`. The first review regression run had two absent-field errors plus graphics-depth and fake-cache failures; the later 20-test run observed the implicit-close failure, missing-OSD error and outstanding fake-cache failure before those fixes.

After all review fixes, the full command above passed **21 tests, no skips, in 10.771 seconds**. This includes actual Tesseract OCR twice: the ordinary English case and English with injected OSD absence. `bootstrap_runtime.py --root D:\codex-build\atelier-documents-runtime\v1 --verify` then succeeded and printed the selected executable path. Increased runtime includes rechecking pinned core files at the public OCR execution boundary. These are implementer observations; independent re-review of these changes remains pending.

## What the fixtures prove

The fixture module imports Pillow and pypdf to construct inputs; it does not import the decoder or OCR implementation. PDF geometry uses explicit source operators and independently asserted coordinates. All artwork and text are project-authored analytic fixtures, with no commercial sewing pattern assets.

- PNG/JPEG/TIFF/WebP are exercised across EXIF orientations 1–8. The original `(120,80)` source dimensions, resulting orientation, transformed red landmark and PNG preview are checked. BMP is inspected as a supported type. A two-frame TIFF checks differing frame dimensions and actual pixels. DPI metadata retains approximately 300 × 280 DPI without becoming an asserted physical scale.
- An original PDF declares `/UserUnit=2`, a nonzero crop box and page rotation. A 36-native-unit path interval converts to 0.0254 m. Tests check native path coordinates and unchanged original SHA-256.
- The PDF includes a size OCG initially disabled, an OCMD variant with a `/Not` visibility expression, inherited page resources/crop/rotation, repeated transformed Form objects, an authored clip path and native text. Tests assert preserved associations, distinct Form occurrence references, transformed coordinates and retained clipping constraints.
- Rendering through PDFium checks output dimensions and source-to-image matrices for rotations 0, 90, 180 and 270, including an oversized CropBox whose effective visible area is bounded by the MediaBox. Cap/join/miter state and q/Q restoration have explicit style oracles. An unknown operator produces an inspectable source-local diagnostic.
- Actual Tesseract recognizes `ATELIER SIZE 12` and `CHEST 110 CM` from generated image pixels, with token boxes within the image. Raw TSV/hOCR outputs and actual producer version are retained. No expected-text injection participates in that OCR call.
- Invalid image/PDF data, invalid page requests, page/pixel limits, graphics-stack depth, implicit-close segment limits, invalid OCR options/languages, changed executable/model digests and untrusted runtime identities produce failures. A missing optional model preserves other verified language capabilities.

This is an engineering corpus for the implemented primitives. It does not qualify arbitrary scanned sewing sheets, character languages, chart interpretation, local nonplanarity, curve fitting, manufactured size accuracy or mannequin fit.

## Runtime and pinned acquisition

The implementation was exercised on Windows with Python 3.11.9 and installed 7-Zip 25.01. The acquired runtime cache is `D:\codex-build\atelier-documents-runtime\v1`. `runtime-files.json` records 172 hashed extracted/model/config resources totaling 116,353,714 bytes, excluding the downloaded installer archive. This is a build/test cache, not a packaged Atelier release.

| Resource | Pin and verified evidence |
| --- | --- |
| Official Tesseract Windows package | `tesseract-ocr-w64-setup-5.5.3.20260724.exe`, 26,573,224 bytes; SHA-256 `bee9e3434bd94fd65387d9be28cd467a41f61b1275383b55b0f59a1331270ae4` |
| Extracted executable | Actual `--version`: `tesseract v5.5.3.20260724`, Leptonica 1.87.0; executable SHA-256 `c66f0f12ed76f6aa455dac97684bbc86756d6a732380bee09122454cfda3f420` |
| English model | Official `tessdata_fast` commit `87416418657359cb625c412a48b6e1d6d41c29bd`, `eng.traineddata`, 4,113,088 bytes; SHA-256 `7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2` |
| Orientation/script model | Same immutable model commit, `osd.traineddata`, 10,562,727 bytes; SHA-256 `9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff` |

The executable package hash was independently computed after downloading and matched the official GitHub release API's digest. The extracted executable was run successfully before selecting this acquisition approach. Release and model authorities are [Tesseract 5.5.3](https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.3) and the [pinned tessdata_fast tree](https://github.com/tesseract-ocr/tessdata_fast/tree/87416418657359cb625c412a48b6e1d6d41c29bd).

Bootstrap verifies downloaded sizes and hashes, extracts the verified installer as an archive, acquires the explicitly pinned models into a separate `models/` directory, copies OCR configuration resources there, and records extracted-file hashes. It does not execute the installer or modify global software installation state. Separating the pinned models prevents an implicit search from choosing the installer's possibly different model generation. Reusing an existing runtime calls `load_runtime`; `--verify` performs cached resource checks against the checked-in package authority.

The checked-in `runtime.files` inventory was derived during R5 remediation by verifying the installer byte count and SHA-256, extracting it again into a fresh temporary directory with 7-Zip 25.01, and hashing those fresh files. Configuration copies use those freshly extracted bytes; model entries use the independently pinned model hashes above. The resulting 172-file inventory matched the existing development cache. Thus the inventory was not accepted merely because a pre-existing cache described itself consistently. `runtime-files.json` is now untrusted evidence: its archive identity, executable/tessdata layout, file inventory and selected model pin map must equal the package authority. All non-model inventory resources are hash checked. Models are checked per language; unused installer model copies are not active capabilities and need not be present for English OCR.

The archive's `tesseract/doc/LICENSE` is present and contains Apache License 2.0; `doc/AUTHORS` is also retained by full extraction. Upstream Tesseract/model licensing and per-dependency notices remain distribution inputs. A complete per-DLL license/SBOM audit and dedicated acquisition of the model repository's license text are **not implemented** by this bootstrap; do not describe all bundled DLLs as licensed under Tesseract's license. The native packaging owner must preserve applicable notices when assembling the shipping resources.

The dependency manifest records the inspected versions below. It does not install Python or resolve a hashed wheel lock; that remains runtime packaging work.

| Python component | Inspected version | Role / licensing evidence |
| --- | --- | --- |
| pypdfium2 / PDFium | 5.12.0 / 152.0.7947.0 | Native rendering/text; installed metadata identifies BSD-3-Clause/Apache-2.0 plus dependency licenses. [Upstream](https://github.com/pypdfium2-team/pypdfium2) |
| pypdf | 6.14.2 | Original PDF objects/content streams; installed metadata identifies BSD-3-Clause. [Upstream](https://github.com/py-pdf/pypdf) |
| Pillow | 12.2.0 | Raster loading/orientation/PNG derivatives; installed metadata identifies MIT-CMU. [Upstream](https://github.com/python-pillow/Pillow) |
| NumPy | 2.4.3 | OCR image/source coordinate transformation |
| OpenCV headless | 5.0.0.93 | Pinned for the planned image/calibration work; not invoked by this slice |
| SciPy / scikit-image | 1.17.1 / 0.26.0 | Pinned for planned numerical/stroke work; not invoked by this slice |
| FlatBuffers Python | 25.12.19 | Selected shared wire runtime; no worker framing or generated-wire integration in this slice |

PyMuPDF is installed in the development environment but is not imported or required by this implementation. Its AGPL/commercial licensing was one reason to avoid assuming it as a mandatory shipping dependency without an explicit project decision.

## Public numerical API

```python
from tools_frontend_documents.models import DecodeLimits, DocumentError
from tools_frontend_documents.raster import inspect_raster, decode_raster
from tools_frontend_documents.pdf import inspect_pdf, extract_pdf_page, render_pdf_page
from tools_frontend_documents.ocr import load_runtime, recognize_text

inspect_raster(data: bytes, limits: DecodeLimits = DecodeLimits()) -> DocumentEvidence
decode_raster(data: bytes, frame_index: int = 0,
              limits: DecodeLimits = DecodeLimits()) -> RasterFrame
inspect_pdf(data: bytes, limits: DecodeLimits = DecodeLimits()) -> DocumentEvidence
extract_pdf_page(data: bytes, page_index: int,
                 limits: DecodeLimits = DecodeLimits()) -> PageEvidence
render_pdf_page(data: bytes, page_index: int, scale: float = 1.,
                limits: DecodeLimits = DecodeLimits()) -> RasterFrame
load_runtime(root: Path) -> OcrRuntime
recognize_text(image: RasterFrame, runtime: OcrRuntime, language: str = 'eng',
               psm: int = 6, timeout_s: float = 60.0) -> OcrResult
```

`DocumentError` is a `ValueError` carrying a stable `code`. Returned records are frozen dataclasses. Collection fields are tuples. Their current fields are:

| Record | Fields and interpretation |
| --- | --- |
| `DecodeLimits` | `max_bytes`, `max_pages`, `max_pixels`, `max_segments`, `max_text`, `max_depth`; positive integer validation |
| `Diagnostic` | `code`, `message`, optional `page_index`, `source_ref`, `region`; current unknown-operator diagnostics generally identify a source operator rather than a computed bounding region |
| `PageInfo` | `index`, original `width`/`height`, `space`, `rotation`, optional `user_unit`, `metres_per_unit`, `media_box`, `crop_box`, `dpi`, `source_to_image`, `effective_box` (PDF MediaBox/CropBox intersection) |
| `DocumentEvidence` | SHA-256 of exact original bytes, detected `media_type`, `pages`, `diagnostics` |
| `PathSegment` | `kind` (`move`, `line`, `cubic`, `close`) and source-coordinate `points` |
| `ClipPath` | Ordered `segments`, `fill_rule`; retained constraints, not already boolean-applied contours |
| `VectorPath` | `source_ref`, source-coordinate `segments`, optional stroke width/color/fill color, dash/phase, fill rule, clip constraints, layer refs, paint-state matrix, `line_cap` (`butt`/`round`/`square`), `line_join` (`miter`/`round`/`bevel`), `miter_limit` |
| `TextToken` | `text`, source-coordinate bounding box, source occurrence ref, optional OCR confidence; native PDF text has no fabricated confidence score |
| `LayerInfo` | `ref`, `name`, optional `visible`, optional membership description; unknown visibility remains `None` |
| `PageEvidence` | `page`, raw `paths`, native `tokens`, `layers`, `diagnostics` |
| `RasterFrame` | Derivative PNG bytes, original source `page` metadata with a renderer/orientation transform, `diagnostics` |
| `OcrRuntime` | Executable/tessdata paths, executable digest, available model-digest pairs, verified runtime-resource digest pairs, `unavailable_models` as `(language, reason)` pairs (`missing`/`unreadable`/`digest_mismatch`). A numerical record, not an authorization token; use-time validation remains mandatory. |
| `OcrResult` | Tokens, raw TSV/hOCR bytes, actual producer version, diagnostics |

`source_to_image` is a row-major 3×3 homogeneous matrix acting on `(x,y,1)`. Source raster coordinates describe original pixel edges with top-left origin; EXIF transformations produce oriented preview coordinates. PDF coordinates remain native PDF user space. `metres_per_unit = user_unit * 0.0254 / 72` is declared PDF-unit conversion evidence; it is not independent capture calibration. Rendering `scale` means pixels per PDFium canvas unit, not a physical DPI assertion. PDFium device mapping is recorded from the actual output image dimensions. OCR boxes are transformed back to the input frame's source space.

Raster DPI metadata is retained without filling `metres_per_unit`. Consumers must retain the original document digest and page reference alongside numerical evidence: current per-page source refs do not independently contain the document digest. Do not apply `VectorPath.matrix` a second time to its already transformed points; it records graphics-state information needed to interpret stroke metrics/style.

## Current limits and diagnostic semantics

Default `DecodeLimits` are 256 MiB/source, 512 pages/frames, 100 million decoded/rendered pixels per page, 500,000 path segments including implicit paint closures, 250,000 PDF characters and combined Form/graphics-state nesting depth 32. Raster format detection accepts PNG, JPEG, TIFF, BMP and WebP from actual bytes. PDF parsing rejects encrypted documents pending a password workflow. HEIC/RAW and other raster adapters are unavailable. No automatic whole-document physical-size claim is made.

Native PDF extraction handles path construction/painting, transforms, standard colors/dashes/caps/joins/miter limits, marked content, Form recursion and rectangular/path clipping constraints. It retains raw geometry rather than reconstructed manufacturing boundaries. Specific limits remain:

- Clip constraints are not boolean-applied to produce clipped segment intervals. Text clipping and unsupported graphics operators are reported. Extended graphics states, custom color spaces, some visibility and paint semantics are not interpreted completely. Later reconstruction must respect those findings.
- OCMD policies/visibility expressions are preserved descriptively with unknown visibility. No full visibility-expression evaluator is implemented. Native PDF text does not yet carry OCG-specific token membership or full layout/reading-order analysis.
- Embedded rasters remain available in the immutable PDF and rendered preview, accompanied by `pdf_embedded_raster`; extracted embedded-image assets are not published by this API. Declared Media/Crop boxes and their effective intersection are represented directly; a complete page-box/interchange metadata model remains future integration work.
- Character/word extraction is PDFium-based and preserves source character references. Missing/unsupported character mappings can become replacement characters; there is no calibrated text-confidence claim.
- PDFium calls are serialized with a process-wide lock because the underlying API is not thread-safe. Independent processes are the intended parallel-execution boundary.

OCR supports explicitly resolved model names, joined language names, text page-segmentation modes 3–13 and timeouts up to 300 seconds. The English model is actually qualified on the authored fixture; acquiring OSD does not implement a separate orientation/script-detection API. Symbol alternatives, recognition across multiple candidate rotations, sewing legends, size charts and semantic interpretation are not implemented here. Tesseract confidence is emitted as a named uncalibrated extractor score, never a probability of correct sewing meaning. hOCR remains an artifact, not trusted HTML to inject into the UI.

OCR output file sizes are checked at 64 MiB each before reading into memory, and token count is capped at 250,000. Process timeout is implemented. Full child-process memory, output-stream and descendant supervision belongs to the worker runtime and is not supplied here. Likewise PDF stream expansion and native decoder allocations occur in underlying libraries before some post-decode bounds are checked. These APIs do not establish hard adversarial resource isolation by themselves.

`load_runtime` binds cache identity to checked-in acquisition pins and checks core resource bytes against the authoritative inventory. It rejects escaping paths and reports per-language model availability. `recognize_text` validates the public record against the selected engine/model pins and layout, then repeats core and model resolution immediately before execution. A missing unrequested OSD model does not disable English. The package manifest is a versioned build authority, not a signature or a defense against modification of the trusted package itself. File changes between verification and process loading remain possible without immutable runtime publication. Atomic shared runtime publication, simultaneous bootstrap contention, incomplete-download cleanup, complete packaged Python isolation and lifecycle supervision remain integration/review work.

`OcrResult` alone does not contain all extraction provenance: the adapter must retain source digest/page, derivative transform, selected language/PSM, engine/model digests and limits beside the raw TSV/hOCR artifacts. Native text tokens currently lack layer membership even when their source OCG is hidden; consumers cannot use those unassociated tokens as evidence of an active size. Full visible-region, operation/diagnostic-growth and decoder-allocation qualification remain open beyond the concrete limit regressions above.

Core returned failure/diagnostic codes currently include `source_invalid`, `source_limit_exceeded`, `source_format_unsupported`, `source_decode_failed`, `page_not_found`, `orientation_unknown`, `resolution_metadata_invalid`, `pdf_password_required`, `pdf_layer_unresolved`, `pdf_object_unresolved`, `pdf_operator_unsupported`, `pdf_embedded_raster`, `pdf_unpainted_path`, `ocr_engine_unavailable`, `ocr_runtime_invalid`, `ocr_language_unavailable`, `ocr_configuration_invalid`, `ocr_execution_failed`, `ocr_output_invalid`, `ocr_timeout` and `ocr_score_uncalibrated`. Source-local unsupported findings preserve inspectable partial evidence; a missing/unresolved capability does not become successful garment reconstruction.

## Remaining integration and review

The assigned slice stops before shared worker framing, job/artifact admission, generic host file APIs, generated wire bindings, source-authority commits, native packaging, calibration math, stroke reconstruction and all Atelier semantics. The detailed execution sequence is in Atelier's `docs/superpowers/plans/2026-09-06-pattern-digitization.md`. Its broader DIG-01/DIG-02 and inclusive alteration/mannequin/fit requirements remain open.

Independent review is assigned to `/root/blender_games/eu_sewing`; the initial report reproduced R1–R6, and this implementation report records their fixes without claiming independent resolution approval. The coordinator and reviewer each independently passed the original 13-test suite, including actual OCR. Re-review of the changed implementation and the final coordinator gate remain separate evidence. This worker remains available for assigned findings and will not expand implementation scope while review runs.

import argparse
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock


REPO_ROOT = Path(__file__).resolve().parents[2]
SIDECAR_DIR = REPO_ROOT / "src-tauri" / "sidecar"
sys.path.insert(0, str(SIDECAR_DIR))

import converter  # noqa: E402


def make_args(**overrides):
    values = {
        "input": r"C:\docs\input.pdf",
        "output_dir": r"C:\docs\converted",
        "pages": None,
        "password": None,
        "image_format": "png",
        "reading_order": "xycut",
        "ocr_mode": "off",
        "ocr_cache_dir": r"C:\cache\pdftomd-ocr",
    }
    values.update(overrides)
    return argparse.Namespace(**values)


class ConverterTests(unittest.TestCase):
    def test_markdown_is_the_only_requested_output(self):
        kwargs = converter.build_convert_kwargs(make_args(), r"C:\docs\converted")
        self.assertEqual(kwargs["format"], "markdown")
        self.assertEqual(
            kwargs["markdown_page_separator"],
            converter.DIGITAL_PAGE_MARKER_TEMPLATE,
        )

    def test_ocr_requests_internal_json_and_full_hybrid_mode(self):
        kwargs = converter.build_convert_kwargs(
            make_args(ocr_mode="always"),
            r"C:\docs\converted",
            input_path=r"C:\temp\input.pdf",
            ocr_url="http://127.0.0.1:54321",
        )
        self.assertEqual(kwargs["format"], "markdown,json")
        self.assertEqual(kwargs["hybrid"], "docling-fast")
        self.assertEqual(kwargs["hybrid_mode"], "full")
        self.assertFalse(kwargs["hybrid_fallback"])
        self.assertNotIn("pages", kwargs)
        self.assertNotIn("password", kwargs)

    def test_reading_order_is_forwarded(self):
        kwargs = converter.build_convert_kwargs(
            make_args(reading_order="off"), r"C:\docs\converted"
        )
        self.assertEqual(kwargs["reading_order"], "off")

    def test_optional_pages_and_password_are_forwarded(self):
        kwargs = converter.build_convert_kwargs(
            make_args(pages="1-3", password="secret"), r"C:\docs\converted"
        )
        self.assertEqual(kwargs["pages"], "1-3")
        self.assertEqual(kwargs["password"], "secret")
        self.assertEqual(kwargs["image_output"], "external")

    def test_password_environment_variable_is_removed_after_parsing(self):
        argv = [
            "converter.py",
            "--input",
            "input.pdf",
            "--output-dir",
            "output",
            "--image-format",
            "png",
            "--ocr-cache-dir",
            r"C:\cache\pdftomd-ocr",
        ]
        with mock.patch.dict(os.environ, {"PDFTOMD_PASSWORD": "secret"}, clear=False):
            with mock.patch.object(sys, "argv", argv):
                args = converter.parse_args()
            self.assertEqual(args.password, "secret")
            self.assertNotIn("PDFTOMD_PASSWORD", os.environ)
            self.assertEqual(args.ocr_mode, "auto")

    def test_parse_selected_pages_normalizes_ranges_and_duplicates(self):
        self.assertEqual(
            converter.parse_selected_pages("3, 1-2, 2", 5),
            [0, 1, 2],
        )

    def test_infer_font_style_uses_flags_and_common_font_names(self):
        self.assertEqual(
            converter.infer_font_style(converter.PDF_FONT_BOLD_FLAG, "Custom"),
            (True, False),
        )
        self.assertEqual(
            converter.infer_font_style(converter.PDF_FONT_ITALIC_FLAG, "Custom"),
            (False, True),
        )
        self.assertEqual(
            converter.infer_font_style(0, "ABCDEE+SourceSans-SemiboldItalic"),
            (True, True),
        )

    def test_extract_digital_font_spans_reads_native_pdf_flags(self):
        try:
            import pymupdf
        except ImportError:
            self.skipTest("PDF font extraction is tested with the bundled runtime")

        with tempfile.TemporaryDirectory() as temp_dir:
            pdf_path = Path(temp_dir) / "styles.pdf"
            document = pymupdf.open()
            page = document.new_page()
            page.insert_text((72, 200), "Bold", fontname="hebo", fontsize=14)
            page.insert_text((72, 230), "Italic", fontname="heit", fontsize=14)
            page.insert_text((72, 260), "Both", fontname="hebi", fontsize=14)
            document.save(pdf_path)
            document.close()

            spans = converter.extract_digital_font_spans(
                str(pdf_path),
                None,
                None,
            )[1]

        styles = {span.text: (span.bold, span.italic) for span in spans}
        self.assertEqual(styles["Bold"], (True, False))
        self.assertEqual(styles["Italic"], (False, True))
        self.assertEqual(styles["Both"], (True, True))

    def test_restore_markdown_emphasis_is_page_scoped_and_removes_markers(self):
        markdown = (
            "<!-- PDF2MD_INTERNAL_PAGE_1 -->\n\n"
            "Normal text Bold text Italic text Both text\n\n"
            "<!-- PDF2MD_INTERNAL_PAGE_2 -->\n\n"
            "Repeated normal. Repeated styled.\n"
        )
        page_spans = {
            1: [
                converter.FontSpan("Normal text "),
                converter.FontSpan("Bold text", bold=True),
                converter.FontSpan("Italic text", italic=True),
                converter.FontSpan("Both text", bold=True, italic=True),
            ],
            2: [
                converter.FontSpan("Repeated normal. "),
                converter.FontSpan("Repeated", bold=True),
                converter.FontSpan(" styled."),
            ],
        }

        restored, count = converter.restore_markdown_emphasis(
            markdown,
            page_spans,
        )

        self.assertNotIn("PDF2MD_INTERNAL_PAGE", restored)
        self.assertIn("**Bold text**", restored)
        self.assertIn("*Italic text*", restored)
        self.assertIn("***Both text***", restored)
        self.assertIn("Repeated normal. **Repeated** styled.", restored)
        self.assertEqual(count, 4)

    def test_restore_markdown_emphasis_does_not_modify_code(self):
        markdown = "`Bold code` and Bold prose"
        spans = [
            converter.FontSpan("Bold code", bold=True),
            converter.FontSpan("and "),
            converter.FontSpan("Bold prose", bold=True),
        ]

        restored, count = converter.apply_font_spans_to_markdown(markdown, spans)

        self.assertEqual(restored, "`Bold code` and **Bold prose**")
        self.assertEqual(count, 1)

    def test_restore_markdown_emphasis_joins_adjacent_same_style_spans(self):
        restored, count = converter.apply_font_spans_to_markdown(
            "Bold words together",
            [
                converter.FontSpan("Bold", bold=True),
                converter.FontSpan("words", bold=True),
                converter.FontSpan("together"),
            ],
        )

        self.assertEqual(restored, "**Bold words** together")
        self.assertEqual(count, 1)

    def test_unwrap_synthetic_page_table_replaces_html_breaks(self):
        markdown = (
            "|![](<input_images/banner.png>)<br><br>**Heading**<br><br>"
            "First paragraph.<br><br><br>Second paragraph.|\n"
            "|---|\n\n"
        )

        normalized = converter.unwrap_synthetic_page_tables(markdown)

        self.assertEqual(
            normalized,
            "![](<input_images/banner.png>)\n\n**Heading**\n\n"
            "First paragraph.\n\nSecond paragraph.\n\n",
        )
        self.assertNotIn("<br", normalized)

    def test_unwrap_synthetic_page_table_preserves_real_table(self):
        markdown = (
            "| Description |\n"
            "| --- |\n"
            "| ![](figure.png)<br><br>Caption |\n"
        )

        self.assertEqual(
            converter.unwrap_synthetic_page_tables(markdown),
            markdown,
        )

    def test_restore_digital_emphasis_removes_markers_when_inspection_fails(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            markdown_path = Path(temp_dir) / "input.md"
            markdown_path.write_text(
                "<!-- PDF2MD_INTERNAL_PAGE_1 -->\n\nPlain text\n",
                encoding="utf-8",
            )
            with mock.patch.object(
                converter,
                "extract_digital_font_spans",
                side_effect=RuntimeError("font inspection failed"),
            ):
                count, warning = converter.restore_digital_emphasis(
                    "input.pdf",
                    str(markdown_path),
                    None,
                    None,
                )

            result = markdown_path.read_text(encoding="utf-8")

        self.assertEqual(result, "Plain text\n")
        self.assertEqual(count, 0)
        self.assertEqual(warning, "font inspection failed")

    def test_ocr_cache_routes_each_model_provider_under_app_data(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            environment = converter.configure_ocr_cache(temp_dir)

            for name in (
                "HF_HOME",
                "HUGGINGFACE_HUB_CACHE",
                "TORCH_HOME",
                "EASYOCR_MODULE_PATH",
                "DOCLING_CACHE_DIR",
                "XDG_CACHE_HOME",
            ):
                configured = Path(environment[name])
                self.assertTrue(configured.is_dir())
                self.assertTrue(configured.is_relative_to(Path(temp_dir)))
            self.assertEqual(
                environment["DOCLING_INFERENCE_COMPILE_TORCH_MODELS"],
                "false",
            )

    def test_deskew_accepts_flat_opencv_five_line_shape(self):
        try:
            import cv2
            import numpy as np
        except ImportError:
            self.skipTest("OpenCV preprocessing is tested with the bundled runtime")

        image = np.full((200, 200, 3), 255, dtype=np.uint8)
        flat_lines = np.array([[0, 10, 180, 10], [0, 20, 180, 20]], dtype=np.int32)
        with mock.patch.object(cv2, "HoughLinesP", return_value=flat_lines):
            result = converter.deskew(image)

        self.assertEqual(result.shape, image.shape)

    def test_ocr_server_diagnostics_are_attached_to_quiet_cli_failure(self):
        error = subprocess.CalledProcessError(1, ["java"], output="")
        converter.attach_ocr_server_diagnostics(
            error,
            converter.deque(["backend request failed", "trace detail"]),
        )

        self.assertIn("OCR server diagnostics", error.output)
        self.assertIn("trace detail", error.output)

    def test_detect_scan_pages_finds_low_text_image_page(self):
        class FakePage:
            def __init__(self, text, images):
                self._text = text
                self.images = images

            def extract_text(self):
                return self._text

        fake_reader = types.SimpleNamespace(
            is_encrypted=False,
            pages=[
                FakePage("A normal digital page with plenty of selectable text.", []),
                FakePage("", [object()]),
            ],
        )
        fake_pypdf = types.SimpleNamespace(PdfReader=lambda _path: fake_reader)
        with mock.patch.dict(sys.modules, {"pypdf": fake_pypdf}):
            required, pages = converter.detect_scan_pages(
                "input.pdf",
                None,
                None,
            )
        self.assertTrue(required)
        self.assertEqual(pages, [1])

    def test_detect_scan_pages_ignores_blank_page_without_an_image(self):
        page = types.SimpleNamespace(images=[], extract_text=lambda: "")
        reader = types.SimpleNamespace(is_encrypted=False, pages=[page])
        with mock.patch.dict(
            sys.modules,
            {"pypdf": types.SimpleNamespace(PdfReader=lambda _path: reader)},
        ):
            required, pages = converter.detect_scan_pages("input.pdf", None, None)
        self.assertFalse(required)
        self.assertEqual(pages, [])

    def test_full_page_json_asset_detection_uses_area_threshold(self):
        data = {
            "items": [
                {
                    "type": "picture",
                    "page number": 1,
                    "bounding box": [0, 0, 1000, 1500],
                    "path": "input_images/page.png",
                },
                {
                    "type": "figure",
                    "page number": 1,
                    "bounding box": [0, 0, 300, 200],
                    "path": "input_images/chart.png",
                },
            ]
        }
        assets = converter.full_page_assets_from_json(data, [(1000, 1500)])
        self.assertEqual(assets, {"page.png"})

    def test_suppress_full_page_image_keeps_smaller_figure(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            assets = root / "input_images"
            assets.mkdir()
            page = assets / "page.png"
            chart = assets / "chart.png"
            page.write_bytes(b"page")
            chart.write_bytes(b"chart")
            markdown = root / "input.md"
            markdown.write_text(
                "![page](input_images/page.png)\n\n"
                "Recognized text\n\n"
                "![chart](input_images/chart.png)\n",
                encoding="utf-8",
            )
            layout = root / "input.json"
            layout.write_text(
                json.dumps(
                    {
                        "items": [
                            {
                                "type": "picture",
                                "page number": 1,
                                "bounding box": [0, 0, 1000, 1500],
                                "path": "input_images/page.png",
                            }
                        ]
                    }
                ),
                encoding="utf-8",
            )
            converter.suppress_full_page_images(
                markdown,
                layout,
                root,
                [(1000, 1500)],
            )
            result = markdown.read_text(encoding="utf-8")
            self.assertNotIn("page.png", result)
            self.assertIn("chart.png", result)
            self.assertFalse(page.exists())
            self.assertTrue(chart.exists())

    def test_publish_ocr_output_replaces_markdown_and_assets(self):
        with tempfile.TemporaryDirectory() as source_dir, tempfile.TemporaryDirectory() as output_dir:
            source = Path(source_dir)
            output = Path(output_dir)
            (source / "input.md").write_text("# OCR", encoding="utf-8")
            (source / "input_images").mkdir()
            (source / "input_images" / "figure.png").write_bytes(b"new")
            (output / "input.md").write_text("# Old", encoding="utf-8")
            (output / "input_images").mkdir()
            (output / "input_images" / "old.png").write_bytes(b"old")

            published = converter.publish_ocr_output(source, output, "input")

            self.assertEqual(published, output / "input.md")
            self.assertEqual(published.read_text(encoding="utf-8"), "# OCR")
            self.assertTrue((output / "input_images" / "figure.png").is_file())
            self.assertFalse((output / "input_images" / "old.png").exists())

    def test_always_mode_routes_to_ocr_conversion(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            input_path = Path(temp_dir) / "input.pdf"
            input_path.write_bytes(b"%PDF-1.7")
            args = make_args(
                input=str(input_path),
                output_dir=temp_dir,
                ocr_mode="always",
            )
            fake_module = types.SimpleNamespace(convert=lambda **_kwargs: None)
            with mock.patch.object(converter, "parse_args", return_value=args):
                with mock.patch.dict(sys.modules, {"opendataloader_pdf": fake_module}):
                    with mock.patch.object(
                        converter,
                        "run_ocr_conversion",
                        return_value=0,
                    ) as run_ocr:
                        exit_code = converter.main()
        self.assertEqual(exit_code, 0)
        run_ocr.assert_called_once()

    def test_invalid_password_takes_priority_over_generic_encrypted_error(self):
        result = converter.classify_password_error(
            "Encrypted PDF could not be opened: invalid password"
        )
        self.assertEqual(result, (3, "Invalid password for this PDF."))

    def test_password_required_is_classified_separately(self):
        result = converter.classify_password_error("Password required for encrypted file")
        self.assertEqual(
            result,
            (2, "This PDF is password-protected. Please provide a password."),
        )

    def test_convert_with_progress_emits_json_protocol(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            calls = []
            output_path = Path(temp_dir) / "input.md"

            def convert(**kwargs):
                calls.append(kwargs)
                output_path.write_text("# Result", encoding="utf-8")

            pdf_module = types.SimpleNamespace(convert=convert)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                exit_code = converter.convert_with_progress(
                    pdf_module,
                    {"input_path": "input.pdf", "format": "markdown"},
                    str(output_path),
                )

        messages = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(exit_code, 0)
        self.assertEqual(calls[0]["format"], "markdown")
        self.assertEqual(messages[0]["type"], "progress")
        self.assertEqual(messages[-1], {
            "type": "complete",
            "output_path": str(output_path),
        })

    def test_convert_with_progress_fails_when_markdown_is_missing(self):
        pdf_module = types.SimpleNamespace(convert=lambda **_kwargs: None)
        output = io.StringIO()
        with tempfile.TemporaryDirectory() as temp_dir:
            missing_path = str(Path(temp_dir) / "missing.md")
            with contextlib.redirect_stdout(output):
                exit_code = converter.convert_with_progress(
                    pdf_module,
                    {"input_path": "input.pdf", "format": "markdown"},
                    missing_path,
                )

        messages = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(exit_code, 5)
        self.assertEqual(messages[-1]["type"], "error")
        self.assertIn("not created", messages[-1]["message"])

    def test_main_returns_invalid_password_code_for_called_process_error(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            input_path = Path(temp_dir) / "input.pdf"
            input_path.write_bytes(b"%PDF-1.7")
            output_dir = Path(temp_dir) / "output"
            output_dir.mkdir()
            args = make_args(input=str(input_path), output_dir=str(output_dir))

            def fail_convert(**_kwargs):
                raise subprocess.CalledProcessError(
                    1,
                    "converter",
                    stderr="Encrypted PDF: invalid password",
                )

            fake_module = types.SimpleNamespace(convert=fail_convert)
            protocol = io.StringIO()
            with mock.patch.object(converter, "parse_args", return_value=args):
                with mock.patch.dict(
                    sys.modules, {"opendataloader_pdf": fake_module}
                ):
                    with contextlib.redirect_stdout(protocol):
                        exit_code = converter.main()

        messages = [json.loads(line) for line in protocol.getvalue().splitlines()]
        self.assertEqual(exit_code, 3)
        self.assertEqual(messages[-1]["type"], "error")
        self.assertIn("Invalid password", messages[-1]["message"])


if __name__ == "__main__":
    unittest.main()

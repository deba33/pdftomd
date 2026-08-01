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
    }
    values.update(overrides)
    return argparse.Namespace(**values)


class ConverterTests(unittest.TestCase):
    def test_markdown_is_the_only_requested_output(self):
        kwargs = converter.build_convert_kwargs(make_args(), r"C:\docs\converted")
        self.assertEqual(kwargs["format"], "markdown")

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
        ]
        with mock.patch.dict(os.environ, {"PDFTOMD_PASSWORD": "secret"}, clear=False):
            with mock.patch.object(sys, "argv", argv):
                args = converter.parse_args()
            self.assertEqual(args.password, "secret")
            self.assertNotIn("PDFTOMD_PASSWORD", os.environ)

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

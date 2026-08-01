#!/usr/bin/env python3
"""
PDF2MD Sidecar Script

Converts PDF files to Markdown using opendataloader-pdf.
Communicates progress to the parent Tauri process via JSON Lines on stdout.

Exit codes:
    0 - Success
    1 - General conversion error
    2 - Password required for encrypted PDF
    3 - Invalid password
    4 - File read error
    5 - Output write error
"""

import argparse
import json
import os
import subprocess
import sys


def emit(msg: dict) -> None:
    """Print a JSON line to stdout and flush immediately."""
    print(json.dumps(msg), flush=True)


def emit_progress(message: str, level: str = "info") -> None:
    """Emit a progress message."""
    emit({"type": "progress", "level": level, "message": message})


def emit_complete(output_path: str) -> None:
    """Emit a completion message."""
    emit({"type": "complete", "output_path": output_path})


def emit_error(message: str) -> None:
    """Emit an error message."""
    emit({"type": "error", "message": message})


def parse_args() -> argparse.Namespace:
    """Parse command-line arguments."""
    parser = argparse.ArgumentParser(
        description="Convert PDF files to Markdown."
    )
    parser.add_argument(
        "--input",
        required=True,
        help="Path to the input PDF file.",
    )
    parser.add_argument(
        "--output-dir",
        required=True,
        help="Path to the output directory.",
    )
    parser.add_argument(
        "--pages",
        default=None,
        help="Page range string (e.g., '1-5' or '1,3,7'). Omit to convert all pages.",
    )
    parser.add_argument(
        "--password",
        default=os.environ.get("PDFTOMD_PASSWORD"),
        help="Password for encrypted PDF files.",
    )
    parser.add_argument(
        "--image-format",
        required=True,
        choices=["png", "jpeg"],
        help="Image extraction format: png or jpeg.",
    )
    parser.add_argument(
        "--reading-order",
        choices=["xycut", "off"],
        default="xycut",
        help="Reading order: layout analysis (xycut) or PDF internal order (off).",
    )
    args = parser.parse_args()
    # Do not leak the password to the Java subprocess spawned by the library.
    os.environ.pop("PDFTOMD_PASSWORD", None)
    return args


def build_convert_kwargs(args: argparse.Namespace, output_dir: str) -> dict:
    """Build keyword arguments supported by opendataloader_pdf.convert()."""
    kwargs = {
        "input_path": args.input,
        "output_dir": output_dir,
        "format": "markdown",
        "image_format": args.image_format,
        "image_output": "external",
        "quiet": True,
        "reading_order": args.reading_order,
    }

    if args.pages is not None:
        kwargs["pages"] = args.pages
    if args.password is not None:
        kwargs["password"] = args.password
    return kwargs


def classify_password_error(message: str) -> tuple[int, str] | None:
    """Map password-related diagnostics to the sidecar protocol exit contract."""
    lowered = message.lower()
    if any(
        marker in lowered
        for marker in ("invalid password", "wrong password", "incorrect password")
    ):
        return 3, "Invalid password for this PDF."
    if "password required" in lowered or "encrypted" in lowered:
        return 2, "This PDF is password-protected. Please provide a password."
    return None


def main() -> int:
    """Main entry point for the converter sidecar."""
    args = parse_args()

    # Validate input file exists and is readable
    if not os.path.exists(args.input):
        emit_error(f"Input file not found: {args.input}")
        return 4

    if not os.path.isfile(args.input):
        emit_error(f"Input path is not a file: {args.input}")
        return 4

    if not os.access(args.input, os.R_OK):
        emit_error(f"Cannot read input file (permission denied): {args.input}")
        return 4

    # Validate output directory is writable
    output_dir = args.output_dir
    if os.path.exists(output_dir) and not os.access(output_dir, os.W_OK):
        emit_error(f"Cannot write to output directory (permission denied): {output_dir}")
        return 5

    # Import opendataloader_pdf
    try:
        import opendataloader_pdf
    except ImportError as e:
        emit_error(f"Failed to import opendataloader_pdf: {e}")
        return 1

    convert_kwargs = build_convert_kwargs(args, output_dir)
    output_path = os.path.join(
        output_dir,
        f"{os.path.splitext(os.path.basename(args.input))[0]}.md",
    )

    # Execute conversion with structured progress reporting
    emit_progress("Starting conversion...")

    try:
        result = convert_with_progress(opendataloader_pdf, convert_kwargs, output_path)
        return result

    except subprocess.CalledProcessError as e:
        # The JAR ran but exited non-zero. Surface its actual output so the
        # underlying cause is visible instead of just the exit status.
        detail_parts = []
        for stream_name in ("stdout", "stderr"):
            stream_value = getattr(e, stream_name, None)
            if stream_value:
                text = stream_value if isinstance(stream_value, str) else str(stream_value)
                detail_parts.append(f"{stream_name}: {text.strip()}")

        detail = "\n".join(detail_parts) if detail_parts else "no output captured from the converter"

        # Emit the captured detail as warnings so it also lands in the console log
        for line in detail.splitlines():
            if line.strip():
                emit_progress(line.strip(), level="error")

        password_error = classify_password_error(detail)
        if password_error is not None:
            exit_code, message = password_error
            emit_error(message)
            return exit_code

        emit_error(f"Converter exited with code {e.returncode}. {detail}")
        return 1

    except FileNotFoundError as e:
        emit_error(f"File not found: {e}")
        return 4

    except PermissionError as e:
        error_msg = str(e).lower()
        # Distinguish between read and write permission errors
        if "write" in error_msg or "output" in error_msg:
            emit_error(f"Write permission denied: {e}")
            return 5
        emit_error(f"Read permission denied: {e}")
        return 4

    except Exception as e:
        error_msg = str(e).lower()

        password_error = classify_password_error(error_msg)
        if password_error is not None:
            exit_code, message = password_error
            emit_error(message)
            return exit_code

        # Detect write errors
        if "permission" in error_msg and ("write" in error_msg or "output" in error_msg):
            emit_error(f"Output write error: {e}")
            return 5

        # General conversion error
        emit_error(f"Conversion failed: {e}")
        return 1


def convert_with_progress(
    pdf_module,
    convert_kwargs: dict,
    output_path: str,
) -> int:
    """Run the official one-call conversion and emit honest coarse progress."""
    emit_progress("Processing pages...")
    pdf_module.convert(**convert_kwargs)
    if not os.path.isfile(output_path):
        emit_error("Converter completed but the Markdown output was not created.")
        return 5
    emit_complete(output_path)
    return 0


if __name__ == "__main__":
    sys.exit(main())

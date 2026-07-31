#!/usr/bin/env python3
"""
PDF Converter Sidecar Script

Converts PDF files to Markdown, HTML, or hybrid format using opendataloader-pdf.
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
        description="Convert PDF files to Markdown, HTML, or hybrid format."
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
        "--format",
        required=True,
        choices=["markdown", "html", "hybrid"],
        help="Output format: markdown, html, or hybrid.",
    )
    parser.add_argument(
        "--pages",
        default=None,
        help="Page range string (e.g., '1-5' or '1,3,7'). Omit to convert all pages.",
    )
    parser.add_argument(
        "--password",
        default=None,
        help="Password for encrypted PDF files.",
    )
    parser.add_argument(
        "--image-format",
        required=True,
        choices=["png", "jpeg", "webp"],
        help="Image extraction format: png, jpeg, or webp.",
    )
    parser.add_argument(
        "--image-quality",
        required=True,
        type=int,
        choices=[50, 75, 90, 100],
        help="Image quality percentage: 50, 75, 90, or 100.",
    )
    return parser.parse_args()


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

    # Build conversion parameters
    convert_kwargs = {
        "input_path": args.input,
        "output_dir": output_dir,
        "format": args.format,
        "image_format": args.image_format,
        "image_quality": args.image_quality,
    }

    if args.pages is not None:
        convert_kwargs["pages"] = args.pages

    if args.password is not None:
        convert_kwargs["password"] = args.password

    # Execute conversion with structured progress reporting
    emit_progress("Starting conversion...")

    try:
        result = convert_with_progress(opendataloader_pdf, args, convert_kwargs, output_dir)
        return result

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

        # Detect password-related errors
        if "password required" in error_msg or "encrypted" in error_msg:
            emit_error("This PDF is password-protected. Please provide a password.")
            return 2

        if "invalid password" in error_msg or "wrong password" in error_msg or "incorrect password" in error_msg:
            emit_error("Invalid password for this PDF.")
            return 3

        # Detect write errors
        if "permission" in error_msg and ("write" in error_msg or "output" in error_msg):
            emit_error(f"Output write error: {e}")
            return 5

        # General conversion error
        emit_error(f"Conversion failed: {e}")
        return 1


def get_page_count(pdf_module, input_path: str, password: str | None = None) -> int | None:
    """Attempt to get the total page count from the PDF.

    Returns the page count or None if it cannot be determined.
    """
    try:
        if hasattr(pdf_module, "get_page_count"):
            kwargs = {"input_path": input_path}
            if password is not None:
                kwargs["password"] = password
            return pdf_module.get_page_count(**kwargs)
    except Exception:
        pass
    return None


def parse_page_list(pages_str: str | None, total_pages: int | None) -> list[int] | None:
    """Parse page range string into a list of page numbers.

    Returns a list of 1-indexed page numbers, or None if all pages should be processed.
    """
    if pages_str is None:
        return None

    pages = []
    for part in pages_str.split(","):
        part = part.strip()
        if "-" in part:
            start_str, end_str = part.split("-", 1)
            start = int(start_str.strip())
            end = int(end_str.strip())
            pages.extend(range(start, end + 1))
        else:
            pages.append(int(part))

    return sorted(set(pages))


def extract_images_for_page(
    pdf_module,
    input_path: str,
    output_dir: str,
    page_num: int,
    image_format: str,
    image_quality: int,
    password: str | None = None,
) -> None:
    """Extract images for a single page, logging failures as warnings.

    Image extraction failures do not abort conversion — they are logged
    as warnings and processing continues for remaining pages.
    """
    try:
        if hasattr(pdf_module, "extract_images"):
            kwargs = {
                "input_path": input_path,
                "output_dir": output_dir,
                "pages": str(page_num),
                "image_format": image_format,
                "image_quality": image_quality,
            }
            if password is not None:
                kwargs["password"] = password
            pdf_module.extract_images(**kwargs)
    except Exception as e:
        # Log image extraction failure as warning and continue processing
        emit_progress(
            f"Image extraction failed for page {page_num}, skipping: {e}",
            level="warning",
        )


def convert_with_progress(
    pdf_module,
    args: argparse.Namespace,
    convert_kwargs: dict,
    output_dir: str,
) -> int:
    """Run conversion with per-page progress reporting and graceful image handling.

    Emits structured JSON Lines progress messages for each page processed.
    Image extraction failures are logged as warnings without aborting conversion.

    Returns:
        Exit code (0 for success, non-zero for failure).
    """
    total_pages = get_page_count(pdf_module, args.input, args.password)
    page_list = parse_page_list(args.pages, total_pages)

    # If we can determine page count, emit per-page progress
    if total_pages is not None:
        pages_to_process = page_list if page_list is not None else list(range(1, total_pages + 1))
        num_pages = len(pages_to_process)

        emit_progress(f"Converting {num_pages} page(s)...")

        for i, page_num in enumerate(pages_to_process, start=1):
            emit_progress(f"Processing page {page_num} of {total_pages}...")

            # Attempt image extraction for this page with error handling
            extract_images_for_page(
                pdf_module,
                args.input,
                output_dir,
                page_num,
                args.image_format,
                args.image_quality,
                args.password,
            )

        # Run the full conversion (text content extraction)
        emit_progress("Finalizing conversion output...")
        result = pdf_module.convert(**convert_kwargs)
        output_path = result if isinstance(result, str) else str(output_dir)
        emit_complete(output_path)
        return 0

    else:
        # Cannot determine page count — fall back to single-call conversion
        # with image extraction failure handling via a progress callback
        emit_progress("Processing pages...")

        # If the library supports a progress callback, use it
        if hasattr(pdf_module, "convert") and "progress_callback" in (
            getattr(pdf_module.convert, "__code__", None)
            and pdf_module.convert.__code__.co_varnames
            or []
        ):
            def on_progress(page: int, total: int) -> None:
                emit_progress(f"Processing page {page} of {total}...")

            convert_kwargs["progress_callback"] = on_progress

        result = pdf_module.convert(**convert_kwargs)
        output_path = result if isinstance(result, str) else str(output_dir)
        emit_complete(output_path)
        return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""
PDF2MD converter sidecar.

The fast path delegates digital PDFs directly to opendataloader-pdf. The OCR
path detects image-only pages, normalizes photographed pages into a temporary
PDF, starts OpenDataLoader's local hybrid OCR backend, and publishes Markdown
beside the original PDF.
"""

from __future__ import annotations

import argparse
from collections import deque
from collections.abc import Callable
from dataclasses import dataclass
import json
import math
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from typing import Any
from urllib.error import URLError
from urllib.parse import unquote
from urllib.request import urlopen
import uuid


OCR_STARTUP_TIMEOUT_SECONDS = 15 * 60
OCR_HEALTH_POLL_SECONDS = 0.5
OCR_PROGRESS_INTERVAL_SECONDS = 10
MIN_MEANINGFUL_TEXT_CHARS = 20
MIN_DOCUMENT_CONTOUR_AREA_RATIO = 0.50
FULL_PAGE_IMAGE_AREA_RATIO = 0.85
OCR_RENDER_DPI = 300
DIGITAL_PAGE_MARKER_TEMPLATE = "<!-- PDF2MD_INTERNAL_PAGE_%page-number% -->"
DIGITAL_PAGE_MARKER_PATTERN = re.compile(
    r"<!-- PDF2MD_INTERNAL_PAGE_(\d+) -->"
)
HTML_BREAK_PATTERN = re.compile(r"<br\s*/?>", re.IGNORECASE)
SINGLE_COLUMN_TABLE_DELIMITER_PATTERN = re.compile(
    r"^\|\s*:?-{3,}:?\s*\|\s*$"
)
PDF_FONT_ITALIC_FLAG = 1 << 1
PDF_FONT_BOLD_FLAG = 1 << 4


@dataclass(frozen=True)
class FontSpan:
    """A PDF text span and the emphasis encoded by its font metadata."""

    text: str
    bold: bool = False
    italic: bool = False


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
    parser = argparse.ArgumentParser(description="Convert PDF files to Markdown.")
    parser.add_argument("--input", required=True, help="Path to the input PDF file.")
    parser.add_argument("--output-dir", required=True, help="Path to the output directory.")
    parser.add_argument(
        "--pages",
        default=None,
        help="Page range string (for example, '1-5' or '1,3,7').",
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
        help="Image extraction format.",
    )
    parser.add_argument(
        "--reading-order",
        choices=["xycut", "off"],
        default="xycut",
        help="Reading order strategy.",
    )
    parser.add_argument(
        "--ocr-mode",
        choices=["auto", "always", "off"],
        default="auto",
        help="OCR behavior for scanned or photographed documents.",
    )
    parser.add_argument(
        "--ocr-cache-dir",
        required=True,
        help="Writable app-local directory for OCR model caches.",
    )
    args = parser.parse_args()
    # Do not leak the password to the Java or OCR subprocesses.
    os.environ.pop("PDFTOMD_PASSWORD", None)
    return args


def build_convert_kwargs(
    args: argparse.Namespace,
    output_dir: str,
    *,
    input_path: str | None = None,
    ocr_url: str | None = None,
) -> dict:
    """Build keyword arguments supported by opendataloader_pdf.convert()."""
    is_ocr = ocr_url is not None
    kwargs = {
        "input_path": input_path or args.input,
        "output_dir": output_dir,
        # JSON is an internal OCR artifact used only to remove redundant
        # full-page scans. Only Markdown is published to the user.
        "format": "markdown,json" if is_ocr else "markdown",
        "image_format": args.image_format,
        "image_output": "external",
        "quiet": True,
        "reading_order": args.reading_order,
    }

    if is_ocr:
        kwargs.update(
            {
                "hybrid": "docling-fast",
                "hybrid_mode": "full",
                "hybrid_url": ocr_url,
                "hybrid_timeout": "0",
                "hybrid_fallback": False,
            }
        )
    else:
        kwargs["markdown_page_separator"] = DIGITAL_PAGE_MARKER_TEMPLATE
        if args.pages is not None:
            kwargs["pages"] = args.pages
        if args.password is not None:
            kwargs["password"] = args.password
    return kwargs


def parse_selected_pages(page_spec: str | None, total_pages: int) -> list[int]:
    """Return zero-based page indexes for the validated page-range syntax."""
    if not page_spec:
        return list(range(total_pages))

    selected: set[int] = set()
    for raw_part in page_spec.split(","):
        part = raw_part.strip()
        if "-" in part:
            start_text, end_text = part.split("-", 1)
            start, end = int(start_text), int(end_text)
            selected.update(range(start - 1, end))
        else:
            selected.add(int(part) - 1)

    indexes = sorted(index for index in selected if 0 <= index < total_pages)
    if not indexes:
        raise ValueError("The selected page range does not contain a PDF page.")
    return indexes


def infer_font_style(flags: int, font_name: str) -> tuple[bool, bool]:
    """Infer bold and italic from PDF font flags with a conservative name fallback."""
    normalized_name = re.sub(r"[^a-z0-9]+", "", font_name.casefold())
    bold = bool(flags & PDF_FONT_BOLD_FLAG) or any(
        marker in normalized_name
        for marker in ("semibold", "demibold", "bold", "black", "heavy")
    )
    italic = bool(flags & PDF_FONT_ITALIC_FLAG) or any(
        marker in normalized_name for marker in ("italic", "oblique", "slanted")
    )
    return bold, italic


def extract_digital_font_spans(
    input_path: str,
    page_spec: str | None,
    password: str | None,
) -> dict[int, list[FontSpan]]:
    """Extract visible digital-text spans and font emphasis for selected PDF pages."""
    try:
        import pymupdf as fitz
    except ImportError as error:
        raise RuntimeError(
            "Digital font-style restoration requires the bundled PyMuPDF dependency."
        ) from error

    document = fitz.open(input_path)
    try:
        if document.needs_pass and not password:
            raise RuntimeError("This PDF is password-protected. Please provide a password.")
        if document.needs_pass and not document.authenticate(password):
            raise RuntimeError("Invalid password for this PDF.")

        pages: dict[int, list[FontSpan]] = {}
        for page_index in parse_selected_pages(page_spec, document.page_count):
            page = document.load_page(page_index)
            page_spans: list[FontSpan] = []
            page_data = page.get_text("dict", sort=True)
            for block in page_data.get("blocks", []):
                if block.get("type", 0) != 0:
                    continue
                for line in block.get("lines", []):
                    for span in line.get("spans", []):
                        text = str(span.get("text", ""))
                        if not text.strip() or span.get("alpha", 255) == 0:
                            continue
                        char_flags = span.get("char_flags")
                        if (
                            isinstance(char_flags, int)
                            and not char_flags & ((1 << 3) | (1 << 4))
                        ):
                            continue
                        flags = int(span.get("flags", 0))
                        bold, italic = infer_font_style(
                            flags,
                            str(span.get("font", "")),
                        )
                        page_spans.append(FontSpan(text, bold, italic))
            pages[page_index + 1] = page_spans
        return pages
    finally:
        document.close()


def flexible_span_pattern(text: str) -> re.Pattern[str] | None:
    """Build a whitespace-tolerant, word-bounded pattern for a PDF span."""
    stripped = text.strip()
    if not stripped:
        return None
    tokens = re.split(r"\s+", stripped)
    body = r"[ \t\r\n]+".join(re.escape(token) for token in tokens)
    prefix = r"(?<!\w)" if stripped[0].isalnum() else ""
    suffix = r"(?!\w)" if stripped[-1].isalnum() else ""
    return re.compile(prefix + body + suffix)


def markdown_code_ranges(markdown: str) -> list[tuple[int, int]]:
    """Return fenced and inline-code ranges that must not receive emphasis markers."""
    ranges = [
        match.span()
        for match in re.finditer(
            r"(?ms)^(```|~~~)[^\n]*\n.*?^\1[ \t]*$",
            markdown,
        )
    ]
    ranges.extend(
        match.span()
        for match in re.finditer(r"(?<!`)`[^`\r\n]+`(?!`)", markdown)
    )
    return sorted(ranges)


def ranges_overlap(
    start: int,
    end: int,
    ranges: list[tuple[int, int]],
) -> bool:
    """Return whether a character range intersects any protected or claimed range."""
    return any(start < other_end and end > other_start for other_start, other_end in ranges)


def find_span_match(
    markdown: str,
    pattern: re.Pattern[str],
    cursor: int,
    claimed: list[tuple[int, int]],
) -> re.Match[str] | None:
    """Align a source span in order, falling back only when a global match is unique."""
    match = pattern.search(markdown, cursor)
    while match is not None and ranges_overlap(*match.span(), claimed):
        match = pattern.search(markdown, match.end())
    if match is not None:
        return match

    candidates = [
        candidate
        for candidate in pattern.finditer(markdown)
        if not ranges_overlap(*candidate.span(), claimed)
    ]
    return candidates[0] if len(candidates) == 1 else None


def apply_font_spans_to_markdown(
    markdown: str,
    spans: list[FontSpan],
) -> tuple[str, int]:
    """Overlay aligned PDF font emphasis without disturbing Markdown structure."""
    cursor = 0
    claimed: list[tuple[int, int]] = []
    protected = markdown_code_ranges(markdown)
    styled_matches: list[tuple[int, int, bool, bool]] = []

    for span in spans:
        pattern = flexible_span_pattern(span.text)
        if pattern is None:
            continue
        match = find_span_match(markdown, pattern, cursor, claimed)
        if match is None:
            continue
        start, end = match.span()
        cursor = max(cursor, end)
        if not (span.bold or span.italic):
            continue
        if not any(character.isalnum() for character in match.group()):
            continue
        if ranges_overlap(start, end, protected):
            continue
        claimed.append((start, end))
        styled_matches.append((start, end, span.bold, span.italic))

    merged: list[tuple[int, int, bool, bool]] = []
    for current in sorted(styled_matches):
        if merged:
            previous = merged[-1]
            gap = markdown[previous[1] : current[0]]
            if (
                previous[2:] == current[2:]
                and not gap.strip()
                and "\n" not in gap
            ):
                merged[-1] = (previous[0], current[1], previous[2], previous[3])
                continue
        merged.append(current)

    result = markdown
    for start, end, bold, italic in reversed(merged):
        marker = "***" if bold and italic else "**" if bold else "*"
        result = f"{result[:start]}{marker}{result[start:end]}{marker}{result[end:]}"
    return result, len(merged)


def restore_markdown_emphasis(
    markdown: str,
    page_spans: dict[int, list[FontSpan]],
) -> tuple[str, int]:
    """Apply digital font styles page-by-page and remove internal page markers."""
    markers = list(DIGITAL_PAGE_MARKER_PATTERN.finditer(markdown))
    if not markers:
        all_spans = [span for spans in page_spans.values() for span in spans]
        return apply_font_spans_to_markdown(markdown, all_spans)

    prefix = markdown[: markers[0].start()].strip("\r\n")
    rendered_pages = [prefix] if prefix else []
    restored_count = 0
    for position, marker in enumerate(markers):
        page_number = int(marker.group(1))
        segment_end = (
            markers[position + 1].start()
            if position + 1 < len(markers)
            else len(markdown)
        )
        segment = markdown[marker.end() : segment_end].strip("\r\n")
        rendered, count = apply_font_spans_to_markdown(
            segment,
            page_spans.get(page_number, []),
        )
        rendered_pages.append(rendered)
        restored_count += count

    result = "\n\n".join(rendered_pages).rstrip()
    if result and markdown.endswith(("\n", "\r")):
        result += "\n"
    return result, restored_count


def unwrap_synthetic_page_tables(markdown: str) -> str:
    """Turn image-backed one-cell page wrappers into ordinary Markdown blocks."""
    lines = markdown.splitlines()
    rendered: list[str] = []
    position = 0
    while position < len(lines):
        row = lines[position].strip()
        delimiter = lines[position + 1].strip() if position + 1 < len(lines) else ""
        following_is_table_row = (
            position + 2 < len(lines) and lines[position + 2].lstrip().startswith("|")
        )
        if (
            row.startswith("|")
            and row.endswith("|")
            and SINGLE_COLUMN_TABLE_DELIMITER_PATTERN.fullmatch(delimiter)
            and not following_is_table_row
        ):
            content = row[1:-1].strip()
            is_image_backed = re.search(r"!\[[^\]]*\]\([^)]+\)", content) is not None
            if is_image_backed and len(HTML_BREAK_PATTERN.findall(content)) >= 2:
                content = HTML_BREAK_PATTERN.sub("\n", content)
                content = re.sub(r"\n{3,}", "\n\n", content).strip()
                rendered.extend(content.splitlines())
                position += 2
                continue

        rendered.append(lines[position])
        position += 1

    result = "\n".join(rendered)
    if result and markdown.endswith(("\n", "\r")):
        result += "\n"
    return result


def restore_digital_emphasis(
    input_path: str,
    markdown_path: str,
    page_spec: str | None,
    password: str | None,
) -> tuple[int, str | None]:
    """Restore bold/italic markers atomically; extraction failure remains non-fatal."""
    output = Path(markdown_path)
    markdown = output.read_text(encoding="utf-8")
    warning: str | None = None
    try:
        page_spans = extract_digital_font_spans(input_path, page_spec, password)
    except Exception as error:
        page_spans = {}
        warning = str(error)

    restored, count = restore_markdown_emphasis(markdown, page_spans)
    restored = unwrap_synthetic_page_tables(restored)
    temporary = output.with_name(f".{output.name}.{uuid.uuid4().hex}.tmp")
    try:
        temporary.write_text(restored, encoding="utf-8")
        os.replace(temporary, output)
    finally:
        temporary.unlink(missing_ok=True)
    return count, warning


def page_has_raster_image(page: Any) -> bool:
    """Return whether pypdf reports at least one image on a page."""
    try:
        return any(True for _ in page.images)
    except Exception:
        # Some malformed image objects cannot be decoded; their presence still
        # makes a low-text page a reasonable OCR candidate.
        resources = page.get("/Resources")
        if resources is None:
            return False
        try:
            xobjects = resources.get("/XObject")
            if xobjects is None:
                return False
            for obj in xobjects.get_object().values():
                resolved = obj.get_object()
                if resolved.get("/Subtype") == "/Image":
                    return True
        except Exception:
            return False
    return False


def detect_scan_pages(
    input_path: str,
    page_spec: str | None,
    password: str | None,
) -> tuple[bool, list[int]]:
    """Detect whether any selected page is image-only and should use OCR."""
    try:
        from pypdf import PdfReader
    except ImportError as error:
        raise RuntimeError(
            "Automatic OCR detection requires the bundled pypdf dependency."
        ) from error

    reader = PdfReader(input_path)
    if reader.is_encrypted:
        if not password or reader.decrypt(password) == 0:
            raise RuntimeError("Cannot inspect the encrypted PDF with the supplied password.")

    indexes = parse_selected_pages(page_spec, len(reader.pages))
    scan_indexes: list[int] = []
    for index in indexes:
        page = reader.pages[index]
        text = page.extract_text() or ""
        meaningful_chars = sum(character.isalnum() for character in text)
        if meaningful_chars < MIN_MEANINGFUL_TEXT_CHARS and page_has_raster_image(page):
            scan_indexes.append(index)
    return bool(scan_indexes), scan_indexes


def order_quad(points: Any) -> Any:
    """Order four OpenCV points as top-left, top-right, bottom-right, bottom-left."""
    import numpy as np

    points = np.asarray(points, dtype="float32").reshape(4, 2)
    ordered = np.zeros((4, 2), dtype="float32")
    coordinate_sum = points.sum(axis=1)
    coordinate_diff = np.diff(points, axis=1).reshape(-1)
    ordered[0] = points[coordinate_sum.argmin()]
    ordered[2] = points[coordinate_sum.argmax()]
    ordered[1] = points[coordinate_diff.argmin()]
    ordered[3] = points[coordinate_diff.argmax()]
    return ordered


def perspective_correct(image: Any) -> Any:
    """Conservatively flatten a photographed document when a strong page contour exists."""
    import cv2
    import numpy as np

    height, width = image.shape[:2]
    scale = min(1.0, 1600.0 / max(height, width))
    preview = (
        cv2.resize(image, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
        if scale < 1.0
        else image
    )
    gray = cv2.cvtColor(preview, cv2.COLOR_BGR2GRAY)
    blurred = cv2.GaussianBlur(gray, (5, 5), 0)
    edges = cv2.Canny(blurred, 50, 150)
    contours, _ = cv2.findContours(edges, cv2.RETR_LIST, cv2.CHAIN_APPROX_SIMPLE)
    preview_area = preview.shape[0] * preview.shape[1]

    quad = None
    for contour in sorted(contours, key=cv2.contourArea, reverse=True)[:12]:
        if cv2.contourArea(contour) < preview_area * MIN_DOCUMENT_CONTOUR_AREA_RATIO:
            break
        perimeter = cv2.arcLength(contour, True)
        approximation = cv2.approxPolyDP(contour, 0.02 * perimeter, True)
        if len(approximation) == 4 and cv2.isContourConvex(approximation):
            quad = approximation.reshape(4, 2).astype("float32") / scale
            break

    if quad is None:
        return image

    top_left, top_right, bottom_right, bottom_left = order_quad(quad)
    target_width = int(
        max(
            np.linalg.norm(bottom_right - bottom_left),
            np.linalg.norm(top_right - top_left),
        )
    )
    target_height = int(
        max(
            np.linalg.norm(top_right - bottom_right),
            np.linalg.norm(top_left - bottom_left),
        )
    )
    if target_width < 200 or target_height < 200:
        return image

    destination = np.array(
        [
            [0, 0],
            [target_width - 1, 0],
            [target_width - 1, target_height - 1],
            [0, target_height - 1],
        ],
        dtype="float32",
    )
    transform = cv2.getPerspectiveTransform(
        np.array([top_left, top_right, bottom_right, bottom_left]),
        destination,
    )
    return cv2.warpPerspective(
        image,
        transform,
        (target_width, target_height),
        flags=cv2.INTER_CUBIC,
        borderMode=cv2.BORDER_REPLICATE,
    )


def deskew(image: Any) -> Any:
    """Correct small residual text-line skew without rotating normal page content."""
    import cv2
    import numpy as np

    gray = cv2.cvtColor(image, cv2.COLOR_BGR2GRAY)
    edges = cv2.Canny(gray, 50, 150)
    lines = cv2.HoughLinesP(
        edges,
        1,
        np.pi / 180,
        threshold=120,
        minLineLength=max(80, image.shape[1] // 5),
        maxLineGap=20,
    )
    if lines is None:
        return image

    angles: list[float] = []
    # OpenCV versions return either (N, 1, 4) or (N, 4).
    for x1, y1, x2, y2 in np.asarray(lines).reshape(-1, 4):
        angle = math.degrees(math.atan2(y2 - y1, x2 - x1))
        if -15.0 <= angle <= 15.0:
            angles.append(angle)
    if not angles:
        return image

    angle = float(np.median(angles))
    if abs(angle) < 0.5 or abs(angle) > 10.0:
        return image
    height, width = image.shape[:2]
    matrix = cv2.getRotationMatrix2D((width / 2, height / 2), angle, 1.0)
    return cv2.warpAffine(
        image,
        matrix,
        (width, height),
        flags=cv2.INTER_CUBIC,
        borderMode=cv2.BORDER_REPLICATE,
    )


def normalize_illumination(image: Any) -> Any:
    """Apply mild denoising and local luminance contrast without binarizing figures."""
    import cv2

    denoised = cv2.medianBlur(image, 3)
    lab = cv2.cvtColor(denoised, cv2.COLOR_BGR2LAB)
    lightness, channel_a, channel_b = cv2.split(lab)
    clahe = cv2.createCLAHE(clipLimit=2.0, tileGridSize=(8, 8))
    enhanced = clahe.apply(lightness)
    return cv2.cvtColor(
        cv2.merge((enhanced, channel_a, channel_b)),
        cv2.COLOR_LAB2BGR,
    )


def normalize_photo(image: Any) -> Any:
    """Run the conservative photo preprocessing pipeline."""
    return normalize_illumination(deskew(perspective_correct(image)))


def build_normalized_pdf(
    input_path: str,
    output_path: str,
    page_spec: str | None,
    password: str | None,
) -> list[tuple[int, int]]:
    """Render selected pages, normalize them, and create an OCR-only temporary PDF."""
    try:
        import cv2
        import pymupdf as fitz
        import numpy as np
    except ImportError as error:
        raise RuntimeError(
            "OCR preprocessing dependencies are missing. Rebuild the runtime with "
            "PyMuPDF, NumPy, and opencv-python-headless."
        ) from error

    source = fitz.open(input_path)
    try:
        if source.needs_pass and not password:
            raise RuntimeError("This PDF is password-protected. Please provide a password.")
        if source.needs_pass and not source.authenticate(password):
            raise RuntimeError("Invalid password for this PDF.")

        indexes = parse_selected_pages(page_spec, source.page_count)
        scale = OCR_RENDER_DPI / 72.0
        target = fitz.open()
        pixel_sizes: list[tuple[int, int]] = []
        try:
            for position, index in enumerate(indexes, start=1):
                emit_progress(f"Preparing page {position} of {len(indexes)} for OCR...")
                page = source.load_page(index)
                pixmap = page.get_pixmap(
                    matrix=fitz.Matrix(scale, scale),
                    colorspace=fitz.csRGB,
                    alpha=False,
                )
                image = np.frombuffer(pixmap.samples, dtype=np.uint8).reshape(
                    pixmap.height,
                    pixmap.width,
                    pixmap.n,
                )
                normalized = normalize_photo(image)
                height, width = normalized.shape[:2]
                pixel_sizes.append((width, height))
                encoded, png = cv2.imencode(".png", normalized)
                if not encoded:
                    raise RuntimeError(f"Could not encode normalized OCR page {position}.")
                output_page = target.new_page(width=width / scale, height=height / scale)
                output_page.insert_image(output_page.rect, stream=png.tobytes())
            target.save(output_path, garbage=4, deflate=True)
        finally:
            target.close()
    finally:
        source.close()
    return pixel_sizes


def configure_ocr_cache(cache_dir: str) -> dict[str, str]:
    """Return a child environment that keeps all downloaded OCR models app-local."""
    root = Path(cache_dir)
    paths = {
        "HF_HOME": root / "huggingface",
        "HUGGINGFACE_HUB_CACHE": root / "huggingface" / "hub",
        "TORCH_HOME": root / "torch",
        "EASYOCR_MODULE_PATH": root / "easyocr",
        "DOCLING_CACHE_DIR": root / "docling",
        "XDG_CACHE_HOME": root / "cache",
    }
    for path in paths.values():
        path.mkdir(parents=True, exist_ok=True)
    environment = os.environ.copy()
    environment.update({name: str(path) for name, path in paths.items()})
    # Docling's optional Torch compilation requires cl.exe on Windows. Keep
    # inference portable so end users do not need Visual Studio Build Tools.
    environment["DOCLING_INFERENCE_COMPILE_TORCH_MODELS"] = "false"
    return environment


def select_local_port() -> int:
    """Select an available loopback TCP port."""
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def drain_server_output(process: subprocess.Popen, tail: deque[str]) -> None:
    """Drain OCR server output so its pipe cannot block."""
    if process.stdout is None:
        return
    for line in process.stdout:
        cleaned = line.strip()
        if cleaned:
            tail.append(cleaned)


def start_ocr_server(cache_dir: str) -> tuple[subprocess.Popen, str, deque[str]]:
    """Start the local English EasyOCR backend and wait until it is healthy."""
    port = select_local_port()
    url = f"http://127.0.0.1:{port}"
    command = [
        sys.executable,
        "-m",
        "opendataloader_pdf.hybrid_server",
        "--host",
        "127.0.0.1",
        "--port",
        str(port),
        "--force-ocr",
        "--ocr-engine",
        "easyocr",
        "--ocr-lang",
        "en",
        "--device",
        "cpu",
        "--log-level",
        "warning",
    ]
    creation_flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
    process = subprocess.Popen(
        command,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=configure_ocr_cache(cache_dir),
        creationflags=creation_flags,
    )
    tail: deque[str] = deque(maxlen=40)
    threading.Thread(
        target=drain_server_output,
        args=(process, tail),
        daemon=True,
    ).start()

    emit_progress(
        "Preparing the local OCR engine. The first run downloads English model files "
        "and can take several minutes."
    )
    deadline = time.monotonic() + OCR_STARTUP_TIMEOUT_SECONDS
    next_progress = time.monotonic() + OCR_PROGRESS_INTERVAL_SECONDS
    while time.monotonic() < deadline:
        if process.poll() is not None:
            detail = "\n".join(tail) or "no server diagnostics were produced"
            raise RuntimeError(f"The local OCR engine failed to start. {detail}")
        try:
            with urlopen(f"{url}/health", timeout=2) as response:
                if 200 <= response.status < 300:
                    emit_progress("OCR engine ready.")
                    return process, url, tail
        except (URLError, TimeoutError, OSError):
            pass
        if time.monotonic() >= next_progress:
            emit_progress("Still preparing OCR models...")
            next_progress += OCR_PROGRESS_INTERVAL_SECONDS
        time.sleep(OCR_HEALTH_POLL_SECONDS)

    stop_ocr_server(process)
    detail = "\n".join(tail)
    raise RuntimeError(
        "Timed out while preparing the OCR engine. Check the internet connection for "
        f"the first run and retry. {detail}"
    )


def stop_ocr_server(process: subprocess.Popen | None) -> None:
    """Stop the per-conversion OCR backend without leaving an orphan process."""
    if process is None or process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=5)


def attach_ocr_server_diagnostics(
    error: subprocess.CalledProcessError,
    tail: deque[str],
) -> None:
    """Preserve backend diagnostics when the quiet Java wrapper exits non-zero."""
    server_detail = "\n".join(tail).strip()
    if not server_detail:
        return
    existing = (error.output or "").strip()
    error.output = "\n".join(
        part for part in (existing, f"OCR server diagnostics:\n{server_detail}") if part
    )


def image_targets(markdown: str) -> list[str]:
    """Return local Markdown image targets."""
    return re.findall(r"!\[[^\]]*\]\(([^)]+)\)", markdown)


def full_page_assets_from_json(
    data: Any,
    page_sizes: list[tuple[int, int]],
) -> set[str]:
    """Collect confidently identified full-page image asset names from OCR JSON."""
    assets: set[str] = set()

    def visit(node: Any) -> None:
        if isinstance(node, list):
            for value in node:
                visit(value)
            return
        if not isinstance(node, dict):
            return

        node_type = str(node.get("type", "")).lower()
        bbox = node.get("bounding box", node.get("bbox"))
        page_number = node.get("page number", node.get("page_no", node.get("page")))
        if node_type in {"image", "picture", "figure"} and isinstance(bbox, list) and len(bbox) == 4:
            try:
                page_index = max(0, int(page_number or 1) - 1)
                page_width, page_height = page_sizes[min(page_index, len(page_sizes) - 1)]
                x1, y1, x2, y2 = (float(value) for value in bbox)
                area = abs(x2 - x1) * abs(y2 - y1)
                # JSON coordinates may use PDF points rather than pixels. Compare
                # ratios after deriving the coordinate-space page dimensions.
                bbox_width = abs(x2 - x1)
                bbox_height = abs(y2 - y1)
                page_ratio = page_width / page_height
                bbox_ratio = bbox_width / bbox_height if bbox_height else 0
                area_ratio = area / (page_width * page_height)
                is_full = (
                    area_ratio >= FULL_PAGE_IMAGE_AREA_RATIO
                    and bbox_ratio > 0
                    and abs(bbox_ratio - page_ratio) / page_ratio <= 0.08
                )
                if is_full:
                    for value in node.values():
                        if isinstance(value, str) and re.search(
                            r"\.(?:png|jpe?g|webp)$", value, re.IGNORECASE
                        ):
                            assets.add(Path(unquote(value)).name.lower())
            except (TypeError, ValueError, ZeroDivisionError):
                pass
        for value in node.values():
            visit(value)

    if page_sizes:
        visit(data)
    return assets


def suppress_full_page_images(
    markdown_path: Path,
    json_path: Path,
    output_dir: Path,
    page_sizes: list[tuple[int, int]],
) -> None:
    """Remove redundant full-page scan references while retaining smaller figures."""
    markdown = unwrap_synthetic_page_tables(
        markdown_path.read_text(encoding="utf-8")
    )
    suppressed_names: set[str] = set()
    if json_path.is_file():
        try:
            suppressed_names.update(
                full_page_assets_from_json(
                    json.loads(json_path.read_text(encoding="utf-8")),
                    page_sizes,
                )
            )
        except (OSError, json.JSONDecodeError):
            emit_progress(
                "Could not inspect OCR layout metadata; retaining uncertain images.",
                level="warning",
            )

    try:
        import cv2
    except ImportError:
        cv2 = None

    targets = image_targets(markdown)
    for raw_target in targets:
        target = raw_target.strip().strip("<>").split(maxsplit=1)[0]
        if re.match(r"^[a-z]+://", target, re.IGNORECASE):
            continue
        relative_path = Path(unquote(target.replace("/", os.sep)))
        asset_path = (output_dir / relative_path).resolve()
        try:
            asset_path.relative_to(output_dir.resolve())
        except ValueError:
            continue

        suppress = asset_path.name.lower() in suppressed_names
        if not suppress and cv2 is not None and asset_path.is_file():
            image = cv2.imread(str(asset_path))
            if image is not None:
                height, width = image.shape[:2]
                for page_width, page_height in page_sizes:
                    page_ratio = page_width / page_height
                    image_ratio = width / height
                    if (
                        abs(image_ratio - page_ratio) / page_ratio <= 0.03
                        and width >= page_width * 0.70
                        and height >= page_height * 0.70
                    ):
                        suppress = True
                        break
        if suppress:
            escaped = re.escape(raw_target)
            markdown = re.sub(
                rf"!\[[^\]]*\]\({escaped}\)[ \t]*\r?\n?",
                "",
                markdown,
            )
            if asset_path.is_file():
                asset_path.unlink()

    markdown = re.sub(r"\n{3,}", "\n\n", markdown)
    markdown_path.write_text(markdown, encoding="utf-8")


def publish_ocr_output(
    temporary_output_dir: Path,
    final_output_dir: Path,
    stem: str,
) -> Path:
    """Atomically publish OCR Markdown and retained assets beside the source PDF."""
    source_markdown = temporary_output_dir / f"{stem}.md"
    if not source_markdown.is_file():
        raise RuntimeError("OCR completed but the Markdown output was not created.")

    final_output_dir.mkdir(parents=True, exist_ok=True)
    final_markdown = final_output_dir / f"{stem}.md"
    source_assets = temporary_output_dir / f"{stem}_images"
    final_assets = final_output_dir / f"{stem}_images"
    token = uuid.uuid4().hex
    staged_markdown = final_output_dir / f".{stem}.{token}.md.tmp"
    staged_assets = final_output_dir / f".{stem}_images.{token}.tmp"
    backup_assets = final_output_dir / f".{stem}_images.{token}.bak"

    shutil.copy2(source_markdown, staged_markdown)
    if source_assets.is_dir():
        shutil.copytree(source_assets, staged_assets)

    moved_old_assets = False
    try:
        if final_assets.exists():
            os.replace(final_assets, backup_assets)
            moved_old_assets = True
        if staged_assets.exists():
            os.replace(staged_assets, final_assets)
        os.replace(staged_markdown, final_markdown)
    except Exception:
        if final_assets.exists():
            shutil.rmtree(final_assets, ignore_errors=True)
        if moved_old_assets and backup_assets.exists():
            os.replace(backup_assets, final_assets)
        raise
    finally:
        staged_markdown.unlink(missing_ok=True)
        if staged_assets.exists():
            shutil.rmtree(staged_assets, ignore_errors=True)

    if backup_assets.exists():
        shutil.rmtree(backup_assets, ignore_errors=True)
    return final_markdown


def classify_password_error(message: str) -> tuple[int, str] | None:
    """Map password-related diagnostics to the sidecar protocol exit contract."""
    lowered = message.lower()
    if any(
        marker in lowered
        for marker in ("invalid password", "wrong password", "incorrect password")
    ):
        return 3, "Invalid password for this PDF."
    if "password required" in lowered or "password-protected" in lowered or "encrypted" in lowered:
        return 2, "This PDF is password-protected. Please provide a password."
    return None


def convert_with_progress(
    pdf_module: Any,
    convert_kwargs: dict,
    output_path: str,
    postprocess: Callable[[], tuple[int, str | None]] | None = None,
) -> int:
    """Run the official one-call conversion and emit honest coarse progress."""
    emit_progress("Processing pages...")
    pdf_module.convert(**convert_kwargs)
    if not os.path.isfile(output_path):
        emit_error("Converter completed but the Markdown output was not created.")
        return 5
    if postprocess is not None:
        emit_progress("Restoring bold and italic formatting from the PDF...")
        restored_count, warning = postprocess()
        if warning:
            emit_progress(
                f"Could not inspect PDF font styles; plain Markdown was kept ({warning}).",
                level="warning",
            )
        elif restored_count:
            emit_progress(
                f"Restored emphasis on {restored_count} digital text run(s)."
            )
    emit_complete(output_path)
    return 0


def run_ocr_conversion(pdf_module: Any, args: argparse.Namespace, output_dir: str) -> int:
    """Normalize selected pages, run local OCR, clean output, and publish it."""
    stem = Path(args.input).stem
    server: subprocess.Popen | None = None
    with tempfile.TemporaryDirectory(prefix="pdftomd-ocr-") as temp_dir_text:
        temp_dir = Path(temp_dir_text)
        normalized_pdf = temp_dir / f"{stem}.pdf"
        pixel_sizes = build_normalized_pdf(
            args.input,
            str(normalized_pdf),
            args.pages,
            args.password,
        )
        try:
            server, url, server_tail = start_ocr_server(args.ocr_cache_dir)
            kwargs = build_convert_kwargs(
                args,
                str(temp_dir),
                input_path=str(normalized_pdf),
                ocr_url=url,
            )
            emit_progress("Recognizing text and document layout...")
            try:
                pdf_module.convert(**kwargs)
            except subprocess.CalledProcessError as error:
                attach_ocr_server_diagnostics(error, server_tail)
                raise
        finally:
            stop_ocr_server(server)

        markdown_path = temp_dir / f"{stem}.md"
        if not markdown_path.is_file():
            emit_error("OCR completed but the Markdown output was not created.")
            return 5
        suppress_full_page_images(
            markdown_path,
            temp_dir / f"{stem}.json",
            temp_dir,
            pixel_sizes,
        )
        published_path = publish_ocr_output(temp_dir, Path(output_dir), stem)
        emit_complete(str(published_path))
        return 0


def main() -> int:
    """Main entry point for the converter sidecar."""
    args = parse_args()

    if not os.path.exists(args.input):
        emit_error(f"Input file not found: {args.input}")
        return 4
    if not os.path.isfile(args.input):
        emit_error(f"Input path is not a file: {args.input}")
        return 4
    if not os.access(args.input, os.R_OK):
        emit_error(f"Cannot read input file (permission denied): {args.input}")
        return 4

    output_dir = args.output_dir
    if os.path.exists(output_dir) and not os.access(output_dir, os.W_OK):
        emit_error(f"Cannot write to output directory (permission denied): {output_dir}")
        return 5

    try:
        import opendataloader_pdf
    except ImportError as error:
        emit_error(f"Failed to import opendataloader_pdf: {error}")
        return 1

    output_path = os.path.join(output_dir, f"{Path(args.input).stem}.md")
    emit_progress("Starting conversion...")

    try:
        use_ocr = args.ocr_mode == "always"
        if args.ocr_mode == "auto":
            try:
                use_ocr, scan_pages = detect_scan_pages(
                    args.input,
                    args.pages,
                    args.password,
                )
                if use_ocr:
                    pages = ", ".join(str(index + 1) for index in scan_pages)
                    emit_progress(
                        f"Image-only content detected on page(s) {pages}; switching to OCR."
                    )
                else:
                    emit_progress("Selectable PDF text detected; using the fast parser.")
            except Exception as error:
                emit_progress(
                    f"Could not auto-detect scanned pages ({error}); using the fast parser. "
                    "Choose Always use OCR to force recognition.",
                    level="warning",
                )
                use_ocr = False

        if use_ocr:
            return run_ocr_conversion(opendataloader_pdf, args, output_dir)

        kwargs = build_convert_kwargs(args, output_dir)
        return convert_with_progress(
            opendataloader_pdf,
            kwargs,
            output_path,
            postprocess=lambda: restore_digital_emphasis(
                args.input,
                output_path,
                args.pages,
                args.password,
            ),
        )

    except subprocess.CalledProcessError as error:
        detail_parts = []
        for stream_name in ("stdout", "stderr"):
            stream_value = getattr(error, stream_name, None)
            if stream_value:
                text = stream_value if isinstance(stream_value, str) else str(stream_value)
                detail_parts.append(f"{stream_name}: {text.strip()}")
        detail = "\n".join(detail_parts) if detail_parts else "no output captured from the converter"
        for line in detail.splitlines():
            if line.strip():
                emit_progress(line.strip(), level="error")
        password_error = classify_password_error(detail)
        if password_error is not None:
            exit_code, message = password_error
            emit_error(message)
            return exit_code
        emit_error(f"Converter exited with code {error.returncode}. {detail}")
        return 1
    except FileNotFoundError as error:
        emit_error(f"File not found: {error}")
        return 4
    except PermissionError as error:
        error_msg = str(error).lower()
        if "write" in error_msg or "output" in error_msg:
            emit_error(f"Write permission denied: {error}")
            return 5
        emit_error(f"Read permission denied: {error}")
        return 4
    except Exception as error:
        error_msg = str(error)
        password_error = classify_password_error(error_msg)
        if password_error is not None:
            exit_code, message = password_error
            emit_error(message)
            return exit_code
        if "permission" in error_msg.lower() and (
            "write" in error_msg.lower() or "output" in error_msg.lower()
        ):
            emit_error(f"Output write error: {error}")
            return 5
        emit_error(f"Conversion failed: {error}")
        return 1


if __name__ == "__main__":
    sys.exit(main())

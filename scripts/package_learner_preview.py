"""Build the PROPOSED v2 learner preview from reviewed, content-pinned documents."""

import argparse
import hashlib
import io
import os
import stat
import sys
import tempfile
import zipfile
from contextlib import ExitStack
from pathlib import Path


REPO = Path(__file__).resolve().parents[1]
# Entries are relative to docs/curriculum/v2. Review the actual learner-facing
# content before changing a pin. Directory names and filename suffixes confer no access.
LEARNER_FILES = {
    "ASSESSMENTS/GRADING_RUBRICS.md": "21b6893f7328468b1fa4e0b79d80032fd9c4c1f38c931a404367ea31a55dcd98",
    "SAFETY_AUTHORIZATION.md": "c5394a90090582c9b2865d2ebba3bafc14a1d68ea31d2a2af12bd9e8097096d2",
    "STUDENT_GUIDE.md": "67b34d1f7f14dba18dda2613a5019e5d83c7ff810aa35e32cfa4bad8b5d02d3d",
    "TEMPLATES/WEEKLY_SCORECARD.md": "831b9029e18b691836b972945e56fd162c8cc637c5b3a7f751a9da92dd55c8a6",
    "WEEKS/W01/EVIDENCE_CHECKLIST.md": "8e7dd6f7c83effec442004752d4a967e29718a551937ab7a12ce539d8beeee71",
    "WEEKS/W01/LABS/FRIDAY_PRACTICAL.md": "8b48a0525a893fa32ab93075bb5d49c6c3a593af55bc1e2981bdff71763fe485",
}
MAX_MEMBER_BYTES = 2 * 1024 * 1024
LABEL = b"PROPOSED formative learner preview. All included material is public. No blind assessment is issued."


def verified_document(name: str, expected_digest: str) -> bytes:
    """Read through directory descriptors on Linux, rejecting links and special files."""
    parts = ("docs", "curriculum", "v2", *name.split("/"))
    directory_flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    with ExitStack() as opened:
        parent = os.open(REPO, directory_flags)
        opened.callback(os.close, parent)
        for part in parts[:-1]:
            parent = os.open(part, directory_flags, dir_fd=parent)
            opened.callback(os.close, parent)
        fd = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
        with os.fdopen(fd, "rb") as source:
            if not stat.S_ISREG(os.fstat(fd).st_mode):
                raise ValueError(f"expected a regular file: {name}")
            data = source.read(MAX_MEMBER_BYTES + 1)
    if len(data) > MAX_MEMBER_BYTES or hashlib.sha256(data).hexdigest() != expected_digest:
        raise ValueError(f"learner document differs from its reviewed version: {name}")
    return data


def preview() -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        archive.comment = LABEL
        for name, digest in sorted(LEARNER_FILES.items()):
            # ZipInfo fixes the timestamp. Write the same bytes that were just checked.
            archive.writestr(zipfile.ZipInfo(name), verified_document(name, digest))
    return buffer.getvalue()


def write_new(output: Path, data: bytes) -> None:
    # Only publish a complete, verified archive. An existing file or link is never replaced.
    with tempfile.NamedTemporaryFile(dir=output.parent) as staged:
        staged.write(data)
        staged.flush()
        os.link(staged.name, output)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="create a new ZIP; omit to verify and print its digest")
    args = parser.parse_args()
    try:
        data = preview()
        if args.output is not None:
            write_new(args.output, data)
    except (OSError, ValueError) as exc:
        print(f"Learner preview refused: {exc}", file=sys.stderr)
        return 1
    print(f"PROPOSED learner preview, {len(LEARNER_FILES)} documents, SHA-256 {hashlib.sha256(data).hexdigest()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

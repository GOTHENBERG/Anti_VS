"""Shared output policy for the offline asset generators."""

import argparse
import tempfile
from pathlib import Path


PROJECT_ROOT = Path(__file__).resolve().parent.parent


def parse_generation_args(parser: argparse.ArgumentParser, generator: str) -> argparse.Namespace:
    parser.add_argument(
        "--out-root",
        type=Path,
        help=(
            "New or empty output directory for the generated assets/ tree. "
            "Defaults to a fresh directory under scratch/generated-assets/."
        ),
    )
    args = parser.parse_args()
    requested = args.out_root
    try:
        assets_path = PROJECT_ROOT / "assets"
        assets = assets_path.resolve()
        if requested is None:
            staging = (PROJECT_ROOT / "scratch" / "generated-assets").resolve()
            if staging == PROJECT_ROOT or staging.is_relative_to(assets) or staging.is_relative_to(assets_path):
                parser.error("default staging directory resolves into repository assets")
            staging.mkdir(parents=True, exist_ok=True)
            args.out_root = Path(tempfile.mkdtemp(prefix=f"{generator}-", dir=staging))
            return args
        root = requested.resolve()
        if root == PROJECT_ROOT or root.is_relative_to(assets) or root.is_relative_to(assets_path):
            parser.error("--out-root must be separate from the repository's assets")
        root.mkdir(parents=True, exist_ok=True)
        if any(root.iterdir()):
            parser.error(f"--out-root must be empty: {root}")
        args.out_root = root
        return args
    except (OSError, RuntimeError) as error:
        parser.error(f"invalid output directory: {error}")

"""Generate the host extension through the shared descriptor/codec pipeline."""
import sys
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/contracts'))
from generator import generate_bundle
generate_bundle(
    ROOT / 'schemas/host/window_host.fbs',
    ROOT / 'crates/tools-frontend-host-tauri/src/generated',
    ROOT / 'packages/host/src/generated',
    ROOT / 'schemas/host/generated/python',
    ROOT / 'schemas/host/generated',
)

"""Install the pinned upstream compiler locally; never modifies machine settings."""
import hashlib, io, os, platform, urllib.request, zipfile
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
TAG = "v25.12.19-2026-02-06-03fffb2"
ASSETS = {
    "Windows": ("Windows.flatc.binary.zip", "68d51916873a3dbdaf7997ddfbbbfd6472b5907ffc62ccc9a88d146bbc0db87d"),
    "Linux": ("Linux.flatc.binary.g%2B%2B-13.zip", "c5e0adf44ffc20556620427eb6f183022d1e94d64f751a6b67e2ebd9cec76c9a"),
    "Darwin": ("Mac.flatc.binary.zip", "2407cfb9060bc4d13ea71550ec27c6635f2fd88fa716ba76493c1be285ce27ab"),
}
def bootstrap():
    system = platform.system()
    name, digest = ASSETS[system]
    if system == "Darwin" and platform.machine() == "x86_64":
        name, digest = "MacIntel.flatc.binary.zip", "a17f2c48d6e09a7d3af6841f4e59861c73b46338c5b02d1f9e73478ceea1fe64"
    cache = Path(os.environ.get("TOOLS_FRONTEND_CONTRACTS_CACHE", str(ROOT / ".tools"))).expanduser().resolve()
    directory = cache / "flatbuffers" / TAG
    exe = directory / ("flatc.exe" if system == "Windows" else "flatc")
    if not exe.exists():
        data = urllib.request.urlopen(f"https://github.com/google/flatbuffers/releases/download/{TAG}/{name}").read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise RuntimeError("Upstream compiler archive checksum mismatch")
        directory.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            member = next(n for n in archive.namelist() if Path(n).name == exe.name)
            exe.write_bytes(archive.read(member))
        os.chmod(exe, 0o755)
    return exe
if __name__ == "__main__":
    print(bootstrap())

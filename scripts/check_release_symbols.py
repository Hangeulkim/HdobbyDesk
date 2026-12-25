"""Regression checks for HdobbyDesk Flutter release artifacts (no network)."""
import argparse
from pathlib import Path
import zipfile


def check_aot(data):
    if data[:4] != b"\x7fELF" or len(data) < 4096:
        raise ValueError("Missing or invalid Flutter AOT image")
    for name in (b"scheduleReleaseCheck", b"VerifiedRelease"):
        if name in data:
            raise ValueError("Unobfuscated Dart update symbol in release")


def check_names(names):
    for name in names:
        path = Path(name.replace("\\", "/"))
        if path.name.lower() == "mapping.txt" or path.suffix.lower() in (
            ".pdb", ".symbols", ".dsym", ".dart", ".jks", ".keystore"
        ) or any(p.lower() in ("private-symbols", "split-debug-info") for p in path.parts):
            raise ValueError("Development file in release")


def check(path):
    if path.is_dir():
        check_names(str(p.relative_to(path)) for p in path.rglob("*"))
        check_aot((path / "data/app.so").read_bytes())
        return
    with zipfile.ZipFile(path) as archive:
        check_names(archive.namelist())
        images = [n for n in archive.namelist()
                  if n == "data/app.so" or (n.startswith("lib/") and n.endswith("/libapp.so"))]
        if not images:
            raise ValueError("No release AOT images")
        for image in images:
            check_aot(archive.read(image))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact", type=Path, help="Windows bundle directory, bundle ZIP or APK")
    check(parser.parse_args().artifact)
    print("Release symbol checks passed")

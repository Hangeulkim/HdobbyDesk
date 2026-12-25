"""Prepare local signed GitHub release assets. Does not upload or run them."""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding

PIN = "f36f9b186e98fee9d7841a5cf132a39bfe6ac920f5be227a650c91fa23a0354c"
EXTENSIONS = {"android": "apk", "android-pq": "apk", "windows": "exe", "macos": "pkg", "nas": None}


def load_key():
    path = Path(os.environ["LOCALAPPDATA"]) / "HdobbyDesk" / "PreviewSigning" / "release.dpapi"
    script = "$s=ConvertTo-SecureString ([Console]::ReadLine()); ([pscredential]::new('release',$s)).GetNetworkCredential().Password"
    shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    env = dict(os.environ, PSMODULEPATH=str(shell.parent / "Modules"))
    raw = subprocess.check_output([str(shell), "-NoProfile", "-NonInteractive", "-Command", script],
                                  input=path.read_bytes().strip()+b"\n", env=env)
    return serialization.load_der_private_key(base64.b64decode(raw), password=None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("channel", choices=EXTENSIONS)
    parser.add_argument("build", type=int)
    parser.add_argument("artifact", help="File path or reviewed NAS image sha256 digest")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not 0 < args.build <= 2147483647:
        parser.error("Invalid build number")
    key = load_key()
    public = key.public_key()
    numbers = public.public_numbers()
    modulus = format(numbers.n, "X")
    if numbers.e != 65537 or hashlib.sha256(modulus.encode()).hexdigest() != PIN:
        parser.error("Unexpected signing identity")
    ext = EXTENSIONS[args.channel]
    args.output.mkdir(parents=True, exist_ok=True)
    if ext:
        source = Path(args.artifact)
        if source.suffix.lower() != "." + ext or not 0 < source.stat().st_size <= 512 * 1024**2:
            parser.error("Invalid artifact")
        asset = args.output / f"{args.channel}-{args.build}.{ext}"
        shutil.copyfile(source, asset)
        with asset.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
    else:
        digest = args.artifact.removeprefix("sha256:")
        if not re.fullmatch("[0-9a-f]{64}", digest):
            parser.error("A reviewed image digest is required")
    message = f"hdobby-v1 {args.channel} {args.build} {digest}\n".encode("ascii")
    sig = key.sign(message, padding.PKCS1v15(), hashes.SHA256())
    public.verify(sig, message, padding.PKCS1v15(), hashes.SHA256())
    (args.output / f"{args.channel}.update").write_bytes(
        message + modulus.encode() + b"\n" + base64.b64encode(sig) + b"\n")
    if not ext:
        (args.output / "release.pem").write_bytes(public.public_bytes(
            serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo))


if __name__ == "__main__":
    main()

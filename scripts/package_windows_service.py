"""Build with x64 CPython 3.12 on Windows, using the verified 2167 native distribution."""
import hashlib
import msilib as m
from msilib import schema, sequence
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE_SHA = "128ae5818d9abbf09460b059af0e39af4fc7417dc2a2c54d98398fce4fa44978"
LAUNCHER = ROOT / "scripts/windows_first_run.cs"
NAME = "HdobbyDesk"


def pack(stage, output):
    product = re.search(r'const string Product = "(.+?)";', LAUNCHER.read_text("utf8"))[1]
    db = m.init_database(str(output), schema, NAME, product, "1.0.2168", NAME)
    def add(table, *rows):
        m.add_data(db, table, list(rows))

    # No custom actions or executable scripts. MSI handles failure rollback.
    add("InstallExecuteSequence", *sequence.InstallExecuteSequence)
    add("InstallUISequence", *(r for r in sequence.InstallUISequence if r[2] > 0))
    add("Property", ("ALLUSERS", "1"), ("ARPNOMODIFY", "1"),
        ("MSIRESTARTMANAGERCONTROL", "Disable"))
    add("LaunchCondition", ("VersionNT64", "64-bit Windows is required."))
    add("Directory", ("TARGETDIR", None, "SourceDir"),
        ("ProgramFiles64Folder", "TARGETDIR", "."),
        ("ProgramMenuFolder", "TARGETDIR", "."),
        ("HostDir", "ProgramFiles64Folder", NAME))
    add("Feature", ("Host", None, NAME, "Remote desktop host", 1, 1, None, 0))
    dirs = {stage: "HostDir"}
    cab = m.CAB("host.cab")
    for i, path in enumerate(sorted(stage.rglob("*")), 1):
        parent = dirs[path.parent]
        entry = "Entry%d" % i
        filename = "F%07d|%s" % (i, path.name)
        if path.is_dir():
            dirs[path] = entry
            add("Directory", (entry, parent, filename))
            continue
        key = "HostExe" if path == stage / "hdobbydesk.exe" else entry
        guid = uuid.uuid5(uuid.UUID(product), path.relative_to(stage).as_posix())
        add("Component", (key, "{%s}" % str(guid).upper(), parent, 256, None, key))
        add("FeatureComponents", ("Host", key))
        index, logical = cab.append(str(path), path.name, key)
        assert logical == key
        add("File", (key, key, filename, path.stat().st_size, None, None, 512, index))

    add("ServiceInstall", ("Host", NAME, "HdobbyDesk Remote Desktop", 16, 2, 257,
        None, None, None, None, "--service", "HostExe", "HdobbyDesk remote desktop host"))
    # Start on install, stop and remove on uninstall. Wait for SCM.
    add("ServiceControl", ("Host", NAME, 0x01 | 0x20 | 0x80, None, 1, "HostExe"))
    add("Shortcut", ("Start", "ProgramMenuFolder", "HDOBBY|HdobbyDesk", "HostExe",
        "[#HostExe]", None, NAME, None, None, None, 1, "HostDir"))
    cab.commit(db)
    db.Commit()


def build(base, flutter, out):
    if not m.Win64 or hashlib.sha256(base.read_bytes()).hexdigest() != BASE_SHA:
        raise ValueError("Expected 64-bit Python and the original 2167 ZIP")
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp) / "bundle"
        msi = Path(tmp) / "host.msi"
        with zipfile.ZipFile(base) as z:
            for item in z.infolist():
                if item.filename not in ("HdobbyDesk.portable", "HEADLESS_WINDOWS.md"):
                    z.extract(item, stage)
        (stage / "LICENSE").write_bytes((ROOT / "LICENCE").read_bytes())
        (stage / "HEADLESS_WINDOWS.md").write_bytes((ROOT / "docs/HEADLESS_WINDOWS.md").read_bytes())
        (stage / "data/app.so").write_bytes((flutter / "windows/app.so").read_bytes())
        assets = stage / "data/flutter_assets"
        for asset in assets.rglob("*"):
            if asset.is_file():
                asset.write_bytes((flutter / "flutter_assets" / asset.relative_to(assets)).read_bytes())
        pack(stage, msi)
        validate(msi, stage)
        exe = out / "HdobbyDesk-Windows-x64-2168.exe"
        csc = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        subprocess.run([str(csc), "/nologo", "/target:winexe", "/platform:x64", "/codepage:65001",
            "/r:System.ServiceProcess.dll", "/win32icon:" + str(ROOT / "flutter/windows/runner/resources/app_icon.ico"),
            "/resource:" + str(msi) + ",host.msi", "/out:" + str(exe), str(LAUNCHER)], check=True)
        if msi.read_bytes() not in exe.read_bytes():
            raise ValueError("Embedded MSI does not match")
        digest = hashlib.sha256(exe.read_bytes()).hexdigest()
        (out / "SHA256SUMS.txt").write_text(f"{digest}  {exe.name}\n", encoding="ascii")


def validate(msi, stage):
    db = m.OpenDatabase(str(msi), m.MSIDBOPEN_READONLY)
    def rows(query):
        view = db.OpenView(query)
        view.Execute(None)
        while (rec := view.Fetch()) is not None:
            yield tuple(rec.GetString(i+1) for i in range(rec.GetFieldCount()))
        view.Close()
    def check(query, expected):
        if list(rows(query)) != expected:
            raise ValueError(query)
    check("SELECT Name,ServiceType,StartType,Arguments,Component_ FROM ServiceInstall",
          [(NAME, "16", "2", "--service", "HostExe")])
    check("SELECT Event,Wait FROM ServiceControl", [("161", "1")])
    check("SELECT Action FROM CustomAction", [])
    check("SELECT Directory_Parent FROM Directory WHERE Directory='HostDir'", [("ProgramFiles64Folder",)])
    check("SELECT Directory_,KeyPath FROM Component WHERE Component='HostExe'", [("HostDir","HostExe")])
    files = list(rows("SELECT FileName,FileSize FROM File"))
    expected = sorted((p.name, str(p.stat().st_size)) for p in stage.rglob("*") if p.is_file())
    if sorted((name.split("|")[-1], size) for name, size in files) != expected:
        raise ValueError("Incomplete MSI")
    print("MSI tables verified:", len(files), "files")


if __name__ == "__main__":
    build(*map(Path, sys.argv[1:]))

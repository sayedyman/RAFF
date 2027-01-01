#!/usr/bin/env python3
"""Make the delta-update assets for a Raff release.

Usage: make-delta.py NEW NEW_VERSION OUTDIR OLD:OLD_VERSION [OLD:OLD_VERSION ...]

NEW and each OLD are either an extracted AppDir (a folder containing
usr/bin/raff) or an .AppImage file (extracted here). Pass several previous
versions (the last few releases) so someone who skipped versions still
downloads one small patch directly to the new release instead of the whole
AppImage; install.sh stops honestly and asks before any full download when
no patch covers the installed version.

The patch is a bsdiff of the uncompressed program file (usr/bin/raff), NOT
of the AppImage. The AppImage is a gzip-compressed squashfs: a small source
change shifts the program's addresses, nearly every compressed block then
differs, and bsdiff of the AppImage was 79,429,504 bytes for 0.26.4 (87% of
the 91,366,592-byte AppImage). The same change patched at program level is
7,758,774 bytes (~8%). Do not go back to patching the AppImage.

Writes into OUTDIR, to upload beside the AppImage in the GitHub release:
  Raff-delta-<old>-to-<new>.bsdiff        one per OLD given
  Raff-delta-<old>-to-<new>.files.tar.gz  only when non-program files
                                          (models, icons, ...) changed
  Raff-binary.sha256                      SHA-256 of the new program file
  Raff-x86_64.AppImage.sha256             when NEW is an .AppImage file

install.sh (and therefore `raff --update` and the in-app update) downloads
only the patch, applies it to the installed program file, and verifies the
result against Raff-binary.sha256. Needs the bsdiff4 package
(pip install bsdiff4) on the release machine only; users apply the patch
with the python3 already on their system. Generation takes several minutes
per old version (bsdiff over a ~217 MB program); keep the extracted AppDirs
or AppImages of the last few releases so the next release can patch from
each of them.
"""
import hashlib
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile

import bsdiff4


def appdir_of(path):
    """(AppDir folder, cleanup dir or None) for an AppDir or .AppImage path."""
    if os.path.isdir(path):
        return path, None
    tmp = tempfile.mkdtemp(prefix="raff-delta-")
    subprocess.run([os.path.abspath(path), "--appimage-extract"],
                   cwd=tmp, check=True, stdout=subprocess.DEVNULL)
    return os.path.join(tmp, "squashfs-root"), tmp


def program_bytes(appdir):
    with open(os.path.join(appdir, "usr/bin/raff"), "rb") as f:
        return f.read()


def other_files(appdir):
    """{relative path: bytes} for everything except the program file."""
    out = {}
    for root, _dirs, files in os.walk(appdir):
        for name in files:
            full = os.path.join(root, name)
            rel = os.path.relpath(full, appdir)
            if rel == os.path.join("usr", "bin", "raff"):
                continue
            with open(full, "rb") as f:
                out[rel] = f.read()
    return out


def main():
    new_path, new_ver, outdir = sys.argv[1:4]
    olds = []
    for spec in sys.argv[4:]:
        path, _, ver = spec.rpartition(":")
        if not path or not ver:
            sys.exit(f"error: expected OLD:OLD_VERSION, got {spec!r}")
        olds.append((path, ver))
    if not olds:
        sys.exit("error: give at least one OLD:OLD_VERSION to patch from")

    new_dir, cleanup = appdir_of(new_path)
    new = program_bytes(new_dir)
    new_others = other_files(new_dir)
    os.makedirs(outdir, exist_ok=True)

    sha = hashlib.sha256(new).hexdigest()
    with open(os.path.join(outdir, "Raff-binary.sha256"), "w") as f:
        f.write(f"{sha}  raff\n")
    if os.path.isfile(new_path):
        with open(new_path, "rb") as f:
            app_sha = hashlib.sha256(f.read()).hexdigest()
        with open(os.path.join(outdir, "Raff-x86_64.AppImage.sha256"), "w") as f:
            f.write(f"{app_sha}  Raff-x86_64.AppImage\n")

    for old_path, old_ver in olds:
        old_dir, old_cleanup = appdir_of(old_path)
        old = program_bytes(old_dir)
        patch = bsdiff4.diff(old, new)
        assert bsdiff4.patch(old, patch) == new, \
            f"patch {old_ver}->{new_ver} does not reconstruct the new program"
        patch_path = os.path.join(
            outdir, f"Raff-delta-{old_ver}-to-{new_ver}.bsdiff")
        with open(patch_path, "wb") as f:
            f.write(patch)
        print(f"delta {old_ver} -> {new_ver}: {len(patch)} bytes "
              f"({len(patch) / len(new) * 100:.1f}% of the program) "
              f"-> {patch_path}", flush=True)

        old_others = other_files(old_dir)
        changed = {rel: data for rel, data in new_others.items()
                   if old_others.get(rel) != data}
        if changed:
            tar_path = os.path.join(
                outdir, f"Raff-delta-{old_ver}-to-{new_ver}.files.tar.gz")
            with tarfile.open(tar_path, "w:gz") as tar:
                for rel, data in sorted(changed.items()):
                    info = tarfile.TarInfo(rel)
                    info.size = len(data)
                    info.mtime = 0
                    tar.addfile(info, io.BytesIO(data))
            print(f"  support files changed ({', '.join(sorted(changed))}): "
                  f"{os.path.getsize(tar_path)} bytes -> {tar_path}",
                  flush=True)
        if old_cleanup:
            shutil.rmtree(old_cleanup, ignore_errors=True)
    if cleanup:
        shutil.rmtree(cleanup, ignore_errors=True)


if __name__ == "__main__":
    main()

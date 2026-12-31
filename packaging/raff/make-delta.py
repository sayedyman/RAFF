#!/usr/bin/env python3
"""Make the delta-update assets for a Raff release.

Usage: make-delta.py OLD.AppImage OLD_VERSION NEW.AppImage NEW_VERSION OUTDIR

Writes OUTDIR/Raff-delta-<old>-to-<new>.bsdiff and
OUTDIR/Raff-x86_64.AppImage.sha256. Upload both beside the AppImage in the
GitHub release; install.sh (and therefore `raff --update` and the in-app
update) then downloads only the patch and verifies the result's SHA-256.
Needs the bsdiff4 package (pip install bsdiff4) on the release machine only;
users apply the patch with the python3 already on their system.
"""
import hashlib, os, sys
import bsdiff4

old_path, old_ver, new_path, new_ver, outdir = sys.argv[1:6]
old = open(old_path, "rb").read()
new = open(new_path, "rb").read()
patch = bsdiff4.diff(old, new)
assert bsdiff4.patch(old, patch) == new, "patch does not reconstruct the new AppImage"
os.makedirs(outdir, exist_ok=True)
patch_path = os.path.join(outdir, f"Raff-delta-{old_ver}-to-{new_ver}.bsdiff")
open(patch_path, "wb").write(patch)
sha = hashlib.sha256(new).hexdigest()
open(os.path.join(outdir, "Raff-x86_64.AppImage.sha256"), "w").write(
    f"{sha}  Raff-x86_64.AppImage\n")
print(f"full {len(new)} bytes, delta {len(patch)} bytes "
      f"({len(patch)/len(new)*100:.1f}% of full) -> {patch_path}")

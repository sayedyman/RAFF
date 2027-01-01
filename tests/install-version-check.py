#!/usr/bin/env python3
"""Mocked tests for Raff install/update version gate (root + packaging)."""
import os, pty, shutil, subprocess, sys, tempfile, pathlib

RAFF = pathlib.Path.home() / "workspace/raff"
PASS, FAIL = [], []

def check(name, cond, detail=""):
    (PASS if cond else FAIL).append(name)
    print(("PASS " if cond else "FAIL ") + name + ("" if cond else f"  {detail}"))

MOCK_CURL = r"""#!/bin/sh
# Mock curl: env MOCK_LATEST, MOCK_LOG. Logs DOWNLOAD only for AppImage fetch.
out=""; url=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2 ;;
    -*) shift ;;
    *) url="$1"; shift ;;
  esac
done
case "$url" in
  *api.github.com*)
    if [ -n "${MOCK_DELTA:-}" ]; then
      printf '{"tag_name": "v%s", "assets": [{"browser_download_url": "https://example.invalid/Raff-x86_64.AppImage"}, {"browser_download_url": "https://example.invalid/%s"}, {"browser_download_url": "https://example.invalid/Raff-binary.sha256"}]}\n' "$MOCK_LATEST" "$MOCK_DELTA"
    else
      printf '{"tag_name": "v%s", "assets": [{"browser_download_url": "https://example.invalid/Raff-x86_64.AppImage"}]}\n' "$MOCK_LATEST"
    fi
    ;;
  *.bsdiff)
    echo "DELTA $url" >> "$MOCK_LOG"
    cat "$MOCK_PATCH" > "$out"
    ;;
  *Raff-binary.sha256)
    cat "$MOCK_SHA" > "$out"
    ;;
  *.AppImage)
    echo "DOWNLOAD $url" >> "$MOCK_LOG"
    printf '#!/bin/sh\necho "raff %s"\n' "$MOCK_LATEST" > "$out"
    ;;
  *install.sh)
    cat "$MOCK_INSTALL_SH"
    ;;
  *.png)
    printf 'png' > "$out"
    ;;
  *) echo "mock curl: unexpected $url" >&2; exit 22 ;;
esac
"""

def fake_raff(path, version, marker=""):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f'#!/bin/sh\n# {marker}\necho "raff {version}"\n')
    path.chmod(0o755)

def run(cmd, env, stdin=subprocess.DEVNULL):
    return subprocess.run(cmd, env=env, stdin=stdin, capture_output=True, text=True, timeout=60)

def run_pty(cmd, env, answer):
    """Run with a pty as stdin/stdout (interactive terminal), feed answer."""
    master, slave = pty.openpty()
    p = subprocess.Popen(cmd, env=env, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
    os.close(slave)
    os.write(master, answer.encode())
    out = b""
    while True:
        try:
            chunk = os.read(master, 4096)
        except OSError:
            break
        if not chunk:
            break
        out += chunk
    p.wait(timeout=60)
    os.close(master)
    return p.returncode, out.decode(errors="replace")

def root_env(home, latest):
    mockbin = home / "mockbin"; mockbin.mkdir(parents=True, exist_ok=True)
    curl = mockbin / "curl"; curl.write_text(MOCK_CURL); curl.chmod(0o755)
    env = dict(os.environ)
    env.update(HOME=str(home), PATH=f"{mockbin}:{os.environ['PATH']}",
               MOCK_LATEST=latest, MOCK_LOG=str(home / "mock.log"),
               MOCK_INSTALL_SH=str(RAFF / "install.sh"))
    return env

def root_case(name, installed, latest, args=(), answer=None):
    home = pathlib.Path(tempfile.mkdtemp(prefix="raff-home-"))
    env = root_env(home, latest)
    app = home / "Applications/Raff.AppImage"
    if installed:
        fake_raff(app, installed, marker="OLD")
    cmd = ["sh", str(RAFF / "install.sh"), *args]
    if answer is None:
        r = run(cmd, env); rc, out = r.returncode, r.stdout + r.stderr
    else:
        rc, out = run_pty(cmd, env, answer)
    log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
    downloaded = "DOWNLOAD" in log
    content = app.read_text() if app.exists() else ""
    return home, rc, out, downloaded, content

# --- root install.sh ---
home, rc, out, dl, content = root_case("fresh", None, "0.25.0")
check("root fresh install downloads without asking", rc == 0 and dl and "0.25.0" in content, f"rc={rc} dl={dl} out={out}")
check("root fresh installs wrapper+desktop", (home/".local/bin/raff").exists() and (home/".local/share/applications/online.sayedportfolio.raff.desktop").exists())

_, rc, out, dl, content = root_case("equal", "0.25.0", "0.25.0")
check("root equal version: up to date, no download", rc == 0 and not dl and "already up to date" in out and "OLD" in content, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("newer-installed", "0.26.1", "0.25.0")
check("root installed newer: up to date, no download", rc == 0 and not dl and "already up to date" in out and "OLD" in content, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("numeric", "0.24.9", "0.24.11", args=("--yes",))
check("root numeric compare 0.24.11 > 0.24.9 is an update, but no delta = no silent full download", rc == 1 and not dl and "OLD" in content and "--full" in out, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("noninteractive", "0.24.0", "0.25.0")
check("root newer + no tty: no download, says how to confirm", rc == 0 and not dl and "OLD" in content and "--yes" in out and "no terminal" in out, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("yes-flag", "0.24.0", "0.25.0", args=("-y",))
check("root newer + -y without delta: stops, never downloads the whole AppImage", rc == 1 and not dl and "OLD" in content and "No delta" in out, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("full-flag", "0.24.0", "0.25.0", args=("--yes", "--full"))
check("root newer + --yes --full explicitly downloads the whole AppImage", rc == 0 and dl and "0.25.0" in content, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("decline", "0.24.0", "0.25.0", answer="n\n")
check("root newer + interactive n: no download", rc == 0 and not dl and "OLD" in content and "Download and install it?" in out, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("accept-decline-full", "0.24.0", "0.25.0", answer="y\nn\n")
check("root newer + y, then n to the whole-AppImage question: no download", rc == 0 and not dl and "OLD" in content and "whole AppImage" in out, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("accept", "0.24.0", "0.25.0", answer="y\ny\n")
check("root newer + interactive y + y to whole AppImage: downloads", rc == 0 and dl and "0.25.0" in content, f"rc={rc} dl={dl} out={out}")

_, rc, out, dl, content = root_case("empty-answer", "0.24.0", "0.25.0", answer="\n")
check("root newer + Enter (default No): no download", rc == 0 and not dl and "OLD" in content, f"rc={rc} dl={dl} out={out}")

# curl | sh shape: stdin is the script pipe, prompt must come via /dev/tty.
# Under a pty (controlling terminal = pty via setsid), feeding n must decline.
home = pathlib.Path(tempfile.mkdtemp(prefix="raff-home-"))
env = root_env(home, "0.25.0")
fake_raff(home / "Applications/Raff.AppImage", "0.24.0", marker="OLD")
master, slave = pty.openpty()
def _ctty():
    os.setsid()
    import fcntl, termios
    fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
p = subprocess.Popen(["sh", "-c", f"cat {RAFF}/install.sh | sh"], env=env,
                     stdin=slave, stdout=slave, stderr=slave, preexec_fn=_ctty, close_fds=True)
os.close(slave)
import time; time.sleep(0.5); os.write(master, b"n\n")
out = b""
while True:
    try: chunk = os.read(master, 4096)
    except OSError: break
    if not chunk: break
    out += chunk
p.wait(timeout=60); os.close(master)
log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
check("root curl|sh prompts via /dev/tty, n declines", p.returncode == 0 and "DOWNLOAD" not in log
      and "Download and install it?" in out.decode(errors="replace"), f"rc={p.returncode} log={log} out={out!r}")

# wrapper --update forwarding
home, rc, out, dl, content = root_case("wrapper-setup", None, "0.24.0")
env = root_env(home, "0.25.0")
(home / "mock.log").write_text("")  # clear the setup install's DOWNLOAD
r = run([str(home / ".local/bin/raff"), "--update"], env)
log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
check("wrapper --update no tty: asks gate, no download", r.returncode == 0 and "DOWNLOAD" not in log and "--yes" in r.stdout,
      f"rc={r.returncode} log={log} out={r.stdout}{r.stderr}")
r = run([str(home / ".local/bin/raff"), "--update", "--yes"], env)
log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
check("wrapper --update --yes without delta: no full download, says --full", r.returncode == 1 and "DOWNLOAD" not in log and "--full" in r.stdout + r.stderr, f"rc={r.returncode} log={log} out={r.stdout}{r.stderr}")
r = run([str(home / ".local/bin/raff"), "--update", "--yes", "--full"], env)
log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
check("wrapper --update --yes --full downloads newer", r.returncode == 0 and "DOWNLOAD" in log, f"rc={r.returncode} log={log} out={r.stdout}{r.stderr}")
r = run([str(home / ".local/bin/raff"), "--update", "--yes"], env)  # now installed == latest
check("wrapper --update --yes when up to date: says so", r.returncode == 0 and "already up to date" in r.stdout,
      f"rc={r.returncode} out={r.stdout}{r.stderr}")

# --- delta update: only the patch is downloaded, program replaced, verified ---
import bz2, hashlib
def _offtout(n):
    b = bytearray(8); y = abs(n)
    for i in range(8):
        b[i] = y & 0xff; y >>= 8
    if n < 0: b[7] |= 0x80
    return bytes(b)
_new_prog = b"#!/bin/sh\necho \"raff 0.25.0\"\n"
_ctrl = bz2.compress(_offtout(0) + _offtout(len(_new_prog)) + _offtout(0))
_diff = bz2.compress(b""); _extra = bz2.compress(_new_prog)
_patch = b"BSDIFF40" + _offtout(len(_ctrl)) + _offtout(len(_diff)) + _offtout(len(_new_prog)) + _ctrl + _diff + _extra
home = pathlib.Path(tempfile.mkdtemp(prefix="raff-home-"))
env = root_env(home, "0.25.0")
env["MOCK_DELTA"] = "Raff-delta-0.24.0-to-0.25.0.bsdiff"
(home / "patch.bsdiff").write_bytes(_patch)
(home / "binary.sha256").write_text(hashlib.sha256(_new_prog).hexdigest() + "  raff\n")
env["MOCK_PATCH"] = str(home / "patch.bsdiff"); env["MOCK_SHA"] = str(home / "binary.sha256")
fake_raff(home / "Applications/Raff.AppDir/usr/bin/raff", "0.24.0", marker="OLD")
(home / "Applications/Raff.AppDir/AppRun").write_text('#!/bin/sh\nexec "$(dirname "$0")/usr/bin/raff" "$@"\n')
(home / "Applications/Raff.AppDir/AppRun").chmod(0o755)
r = run(["sh", str(RAFF / "install.sh"), "--yes"], env)
log = (home / "mock.log").read_text() if (home / "mock.log").exists() else ""
prog = (home / "Applications/Raff.AppDir/usr/bin/raff").read_text()
check("delta update downloads only the patch and installs the verified program",
      r.returncode == 0 and "DELTA" in log and "DOWNLOAD" not in log and "0.25.0" in prog,
      f"rc={r.returncode} log={log} out={r.stdout}{r.stderr}")
check("delta update keeps Raff.AppImage as a link to the AppDir",
      (home / "Applications/Raff.AppImage").is_symlink())

r = run(["sh", str(RAFF / "install.sh"), "--bogus"], root_env(pathlib.Path(tempfile.mkdtemp()), "0.25.0"))
check("root unknown option exits 2", r.returncode == 2, f"rc={r.returncode}")
r = run(["sh", str(RAFF / "install.sh"), "--help"], root_env(pathlib.Path(tempfile.mkdtemp()), "0.25.0"))
check("root --help exits 0", r.returncode == 0 and "--yes" in r.stdout, f"rc={r.returncode}")

# --- packaging/raff/install.sh ---
def pkg_case(installed, candidate, args=(), answer=None):
    base = pathlib.Path(tempfile.mkdtemp(prefix="raff-pkg-"))
    bundle, home = base / "bundle", base / "home"
    bundle.mkdir(); home.mkdir()
    shutil.copy(RAFF / "packaging/raff/install.sh", bundle / "install.sh")
    shutil.copy(RAFF / "packaging/raff/online.sayedportfolio.raff.desktop", bundle)
    for s in (32, 48, 64, 128, 256, 512):
        (bundle / f"raff-icon-{s}.png").write_text("png")
    fake_raff(bundle / "raff", candidate, marker="CANDIDATE")
    if installed:
        fake_raff(home / ".local/bin/raff", installed, marker="OLD")
    env = dict(os.environ); env["HOME"] = str(home)
    cmd = ["sh", str(bundle / "install.sh"), *args]
    if answer is None:
        r = run(cmd, env); rc, out = r.returncode, r.stdout + r.stderr
    else:
        rc, out = run_pty(cmd, env, answer)
    target = home / ".local/bin/raff"
    content = target.read_text() if target.exists() else ""
    return rc, out, content

rc, out, content = pkg_case(None, "0.25.0")
check("pkg fresh install proceeds", rc == 0 and "CANDIDATE" in content, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.25.0", "0.25.0")
check("pkg equal: up to date, nothing installed", rc == 0 and "OLD" in content and "already up to date" in out, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.26.0", "0.25.0")
check("pkg installed newer: up to date, no downgrade", rc == 0 and "OLD" in content and "already up to date" in out, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.24.0", "0.25.0")
check("pkg newer + no tty: nothing installed, says --yes", rc == 0 and "OLD" in content and "--yes" in out, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.24.0", "0.25.0", args=("--yes",))
check("pkg newer + --yes installs", rc == 0 and "CANDIDATE" in content, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.24.0", "0.25.0", answer="n\n")
check("pkg newer + interactive n: nothing installed", rc == 0 and "OLD" in content and "Install it?" in out, f"rc={rc} out={out}")
rc, out, content = pkg_case("0.24.0", "0.25.0", answer="yes\n")
check("pkg newer + interactive yes: installs", rc == 0 and "CANDIDATE" in content, f"rc={rc} out={out}")

print(f"\n{len(PASS)} passed, {len(FAIL)} failed")
sys.exit(1 if FAIL else 0)

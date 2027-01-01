"""Check each release binary in isolation before uploading it."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
NET = ROOT / "ircaemnsu_v010_1024_kb10_b8.bin"
# Update this digest deliberately when promoting a new trained network.
EXPECTED = "61bdb773dc68d25f65d057dc7cd210c70c366f2518e01497da3f629ec6b190ce"
PROBE = """uci
isready
position fen rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
d
position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNB1KBNR w KQkq - 0 1
d
quit
"""


def check(exe, net):
    env = os.environ.copy()
    env.pop("IRCAEMNSU_NNUE_PATH", None)

    def probe(source):
        run = subprocess.run([exe], cwd=exe.parent, env=env, input=PROBE,
                             capture_output=True, text=True, timeout=30, check=True)
        required = {f"id name ircaemnsu {VERSION}", "uciok", "readyok",
                    f"info string NNUE loaded: {source}"}
        if not required.issubset(run.stdout.splitlines()):
            raise RuntimeError(f"{exe.name}: {run.stdout}\n{run.stderr}")
        scores = list(map(int, re.findall(r"NNUE Eval: (-?\d+) cp", run.stdout)))
        if len(scores) != 2 or scores[0] <= 600 or scores[1] >= -600:
            raise RuntimeError(f"{exe.name}: unexpected queen advantage scores {scores}")
        print(exe.name, source, scores)
        return scores

    if net not in exe.read_bytes():
        raise RuntimeError(f"{exe.name}: missing embedded network")
    scores = probe("embedded")
    bench = subprocess.check_output([exe, "bench"], cwd=exe.parent, env=env,
                                    text=True, timeout=180)
    rows = re.findall(r"bestmove (\w+) score\s+(-?\d+) nodes\s+(\d+)", bench)
    if not rows:
        raise RuntimeError(f"{exe.name}: empty benchmark")
    print(exe.name, bench)

    override = exe.parent / "override.bin"
    env["IRCAEMNSU_NNUE_PATH"] = str(override)
    for case, data in (("missing", None), ("truncated", net[:128]), ("zero", bytes(len(net)))):
        if data is not None:
            override.write_bytes(data)
        bad = subprocess.run([exe], cwd=exe.parent, env=env, text=True, timeout=30,
                             input="uci\nisready\ngo depth 1\nquit\n", capture_output=True)
        if (bad.returncode != 1 or "fatal: NNUE initialization failed" not in bad.stderr
                or any(word in bad.stdout for word in ("uciok", "readyok", "bestmove"))):
            raise RuntimeError(f"{exe.name} did not reject {case} NNUE: {bad}")
    override.write_bytes(net)
    if probe("external") != scores:
        raise RuntimeError(f"{exe.name}: external and embedded scores differ")
    return rows


def main(paths):
    net = NET.read_bytes()
    if hashlib.sha256(net).hexdigest() != EXPECTED:
        raise RuntimeError(f"Unexpected NNUE digest for {NET.name}")
    reference = None
    for path in paths:
        with tempfile.TemporaryDirectory() as folder:
            exe = Path(shutil.copy2(path, folder))
            rows = check(exe, net)
            if reference is not None and rows != reference:
                raise RuntimeError(f"Benchmark mismatch for {exe.name}")
            reference = rows


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("Expected at least one engine binary")
    main(sys.argv[1:])

"""Where EV3 Studio is: the game is written in its language and built with its tools.

A checkout of https://github.com/cheerawab/ev3-studio next to this repository, or the folder
named by the environment variable EV3_STUDIO."""
import os
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
STUDIO = pathlib.Path(os.environ.get("EV3_STUDIO") or ROOT.parent / "ev3-studio").resolve()
GLYPHS = STUDIO / "crates" / "ev3-glyphs" / "assets"


def need():
    if not (STUDIO / "Cargo.toml").exists():
        raise SystemExit(f"EV3 Studio not found at {STUDIO}: clone https://github.com/cheerawab/ev3-studio there or set EV3_STUDIO")


def ev3s(args):
    """Runs the EV3 Studio command line; returns the finished process."""
    need()
    exe = STUDIO / "target" / "debug" / "ev3s"
    cmd = [str(exe)] if exe.exists() else ["cargo", "run", "-q", "-p", "ev3s", "--"]
    return subprocess.run(cmd + [str(a) for a in args], cwd=STUDIO, capture_output=True, text=True)


def cargo_example(package, example):
    """Output of an example program of an EV3 Studio crate."""
    need()
    return subprocess.run(["cargo", "run", "-q", "-p", package, "--example", example], cwd=STUDIO, capture_output=True, text=True, check=True).stdout

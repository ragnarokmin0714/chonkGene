#!/usr/bin/env python3
"""Write licenses/THIRD-PARTY.txt: the crates built into the program, each
with its licence and copyright notice, as their licences ask of a copy
handed out.

    python3 tools/licenses/third_party.py          # write it
    python3 tools/licenses/third_party.py --check  # is it up to date? (CI)

What is listed: every crate `chonkgene` is built from on the targets the
releases are for. Run it after changing dependencies.
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "licenses", "THIRD-PARTY.txt")
TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"]
NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)
# Slint is used under its royalty-free licence (PLAN §3.6): its crates
# carry the texts of the other two it can be had under as well.
NOT_USED = re.compile(r"GPL|Slint-Software", re.I)
RULE = "=" * 78

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def cargo(*args):
    run = subprocess.run(["cargo", *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    if run.returncode:
        sys.exit(run.stderr)
    return run.stdout


def shipped():
    """The crates in the program, `(name, version)`."""
    found = set()
    for target in TARGETS:
        tree = cargo("tree", "--locked", "-p", "chonkgene", "-e", "normal", "--target", target,
                     "--prefix", "none", "--format", "{p}")
        for line in tree.splitlines():
            name, version, *rest = line.split()
            # Ours are listed with the folder they are in.
            if not any(r.startswith("(/") or r.startswith("(") and ROOT in r for r in rest):
                found.add((name, version.lstrip("v")))
    return sorted(found)


def notices(folder):
    """The licence files a crate carries: `(path, text)`."""
    found = []
    for sub in ["", "LICENSES", "licenses", "LICENSE"]:
        at = os.path.join(folder, sub)
        if not os.path.isdir(at):
            continue
        for f in sorted(os.listdir(at)):
            path = os.path.join(at, f)
            if (sub or NOTICE.match(f)) and os.path.isfile(path) and not NOT_USED.search(f):
                with open(path, encoding="utf-8", errors="replace") as text:
                    found.append(text.read().replace("\r\n", "\n").strip())
    return found


def listed(crates):
    return [f"{name} {version}" for name, version in crates]


def main():
    crates = shipped()
    if "--check" in sys.argv[1:]:
        with open(OUT, encoding="utf-8") as f:
            has = re.findall(r"^\* (\S+ \S+) \| ", f.read(), re.M)
        if has != listed(crates):
            odd = sorted(set(has) ^ set(listed(crates)))
            sys.exit(f"licenses/THIRD-PARTY.txt is out of date ({', '.join(odd[:8])}): "
                     "run python3 tools/licenses/third_party.py")
        print(f"licenses/THIRD-PARTY.txt: {len(has)} crates, up to date")
        return

    meta = json.loads(cargo("metadata", "--locked", "--format-version", "1"))
    about = {(p["name"], p["version"]): p for p in meta["packages"]}
    texts, bare = {}, []
    for crate in crates:
        p = about[crate]
        found = notices(os.path.dirname(p["manifest_path"]))
        for text in found:
            texts.setdefault(text, []).append(crate)
        if not found:
            bare.append(crate)

    out = ["Third-party software in chonkGene (肉肉賴桌)", RULE, "",
           "chonkGene is built from the open-source crates below. Their licences and",
           "copyright notices follow the list, each text once with the crates it is of.",
           "Slint is used under the Slint Royalty-free Desktop, Mobile, and Web",
           "Applications License 2.0 (https://slint.dev). The Rust standard library is",
           "© The Rust Project Contributors, under the MIT license or Apache License 2.0.",
           "The font's licence and the recordings' credits are in the files beside this one.",
           ""]
    for crate in crates:
        p = about[crate]
        out.append(f"* {crate[0]} {crate[1]} | {p['license'] or 'see its text'} | "
                   f"{p['repository'] or 'https://crates.io/crates/' + crate[0]}")
    out.append("")
    for text, of in sorted(texts.items(), key=lambda t: t[1][0]):
        out += [RULE, "Of: " + ", ".join(listed(of)), RULE, "", text, ""]
    if bare:
        out += [RULE, "These come without a licence file of their own; what they say of themselves:", RULE, ""]
        for crate in bare:
            p = about[crate]
            by = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"])
            out.append(f"{crate[0]} {crate[1]}: {p['license']}, "
                       f"copyright (c) {by or 'the ' + crate[0] + ' authors'}")
        out += ["", "The MIT license:", "", MIT, ""]
        others = {"Apache-2.0": ("Apache License 2.0", "END OF TERMS AND CONDITIONS"),
                  "BSL-1.0": ("Boost Software License 1.0", "Boost Software License - Version 1.0")}
        for spdx, (title, words) in others.items():
            of = [c for c in bare if about[c]["license"] == spdx]
            if of and not any(words in t for t in texts):
                sys.exit(f"{listed(of)}: the text of the {title} is nowhere in the file")
            if of:
                out.append(f"The {title} is printed above, with the crates that carry it.")
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out).rstrip() + "\n")
    print(f"{len(crates)} crates, {len(texts)} texts, {len(bare)} without a file: {OUT}")
    print("\n".join(f"  {c[0]} {c[1]}: {about[c]['license']}" for c in bare))


if __name__ == "__main__":
    main()

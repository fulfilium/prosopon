#!/usr/bin/env python3
# Temporary: splits the README's first command into its parts on a clean runner. Removed before the pull request is ready.
import json, re, subprocess, sys, time, urllib.request

TARGET = sys.argv[1] if len(sys.argv) > 1 else ".#prosopon-example"
rows = []


def timed(name, argv):
    t = time.time()
    done = subprocess.run(argv, capture_output=True, text=True)
    if done.returncode:
        sys.exit(done.stderr[-4000:])
    rows.append((name, time.time() - t))
    return done


timed("flake inputs downloaded", ["nix", "flake", "archive"])
dry = timed("evaluation (with the git dependency's clone)", ["nix", "build", TARGET, "--dry-run"]).stderr
print("\n".join(line for line in dry.splitlines() if "will be" in line))
fetched = []
for line in dry.split("will be fetched", 1)[-1].splitlines()[1:]:
    if line.strip().startswith("/nix/store/"):
        fetched.append(line.strip())
timed("fetched from the public cache (toolchain and tools)", ["nix-store", "--realise", *fetched])

start, done, t0 = {}, [], time.time()
build = subprocess.Popen(["nix", "build", TARGET, "--no-link", "--log-format", "internal-json"], stderr=subprocess.PIPE, text=True)
for line in build.stderr:
    if not line.startswith("@nix "):
        continue
    e = json.loads(line[5:])
    if e["action"] == "start" and e.get("type") == 105:
        start[e["id"]] = (time.time() - t0, re.sub(r"^/nix/store/[a-z0-9]{32}-|\.drv$", "", e["fields"][0]))
    elif e["action"] == "stop" and e["id"] in start:
        at, name = start.pop(e["id"])
        done.append((at, time.time() - t0, name))
if build.wait():
    sys.exit("the build failed")
rows.append(("everything built (wall clock)", time.time() - t0))

t = time.time()
server = subprocess.Popen(["nix", "run", TARGET], stdout=subprocess.DEVNULL)
while True:
    try:
        urllib.request.urlopen("http://127.0.0.1:8788/").read()
        break
    except OSError:
        time.sleep(0.2)
rows.append(("server started and page answered", time.time() - t))
server.kill()

crates = [d for d in done if d[2].startswith(("cargo-src-", "cargo-package-", "cargo-git-", "vendor", "linkLockedDeps"))]
print("\n| part | seconds |\n|---|---|")
for name, seconds in rows:
    print(f"| {name} | {seconds:.0f} |")
print("\n| built here | starts at | seconds |\n|---|---|---|")
if crates:
    print(f"| {len(crates)} crate downloads and vendoring | {min(d[0] for d in crates):.0f} | {max(d[1] for d in crates) - min(d[0] for d in crates):.0f} |")
for at, end, name in sorted(done):
    if (at, end, name) not in crates and end - at >= 1:
        print(f"| {name} | {at:.0f} | {end - at:.0f} |")

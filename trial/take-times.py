#!/usr/bin/env python3
"""Runs the timed measures, three processes each, and writes them with the load of the others.

Usage: trial/take-times.py <results.tsv> [rounds]. The builds must exist (trial/run.sh makes them). The three
rounds are interleaved, so that a disturbance does not fall on the three runs of one measure. Beside
each run stands `others`: how many cores the other programs used while it ran.
"""
import os
import resource
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
CAP = 6_000_000 * 1024
PARTS = ["small", "tried", "mid", "large", "solo", "loose", "car"]
PIN = "0-3"
ONE = {"rapier": "plain", "jolt": "single"}


def runs():
    for library in ["rapier", "jolt"]:
        for part in PARTS:
            # Rapier built with its threads hands each step to another, even for one thread.
            yield ONE[library], ["time", library, "1", part], None
            yield ONE[library], ["time", library, "1", part], PIN
        for part in ["small", "mid", "large", "loose"]:
            yield "single", ["time", library, "8", part], None
            yield "single", ["time", library, "4", part], PIN
        for part in ["small", "mid", "large", "loose", "car"]:
            yield "fast", ["time", library, "1", part], None
    for part in ["small", "mid", "large", "loose", "car"]:
        yield "plain", ["time", "rapier-f64", "1", part], None
        yield "double", ["time", "jolt", "1", part], None
    for build in ["plain", "single"]:
        yield build, ["time", "flat"], None
        yield build, ["time", "flat"], PIN
    for threads in ["1", "8", "0"]:
        yield "single", ["million", threads], None
    for threads in ["1", "4"]:
        yield "single", ["million", threads], PIN


def busy():
    """The seconds of processor used by the whole machine."""
    with open("/proc/stat") as stat:
        fields = [int(x) for x in stat.readline().split()[1:]]
    return (sum(fields[:8]) - fields[3] - fields[4]) / os.sysconf("SC_CLK_TCK")


def own():
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


def main():
    out, rounds = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 3
    begun = time.time()
    with open(out, "w") as results:
        for n in range(rounds):
            for build, args, pin in runs():
                command = [f"{HERE}/target/{build}/release/trial", *args]
                if pin:
                    command = ["taskset", "-c", pin, *command]
                start, before, mine = time.time(), busy(), own()
                done = subprocess.run(command, capture_output=True, text=True, timeout=300,
                                      preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_AS, (CAP, CAP)))
                took = time.time() - start
                others = max(0.0, busy() - before - (own() - mine)) / took
                if done.returncode:
                    print("FAILED", build, args, done.stderr[-300:], flush=True)
                for line in done.stdout.splitlines():
                    if "\t" in line:
                        print(n + 1, build, "4 cores" if pin else "whole", f"{others:.2f}", line, sep="\t", file=results, flush=True)
                if others > 1.0:
                    print(f"disturbed: {others:.1f} cores, {build} {args} {pin}", flush=True)
            print(f"round {n + 1} done, {time.time() - begun:.0f} s", flush=True)


main()

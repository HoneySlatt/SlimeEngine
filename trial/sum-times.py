#!/usr/bin/env python3
"""Sums up the timed runs: of each measure, the three rounds whose machine was the least loaded.

Usage: trial/sum-times.py <results.tsv>. The rounds are chosen on the load of the other programs alone, never
on the times. Prints the median of the three medians and of the three 99th percentiles, the least and
the most of these, and the load of the three rounds.
"""
import collections
import csv
import re
import statistics
import sys

runs = collections.defaultdict(list)
for row in csv.reader(open(sys.argv[1]), delimiter="\t"):
    if "bytes of a copy, the library's" in row[7]:
        continue
    _, build, where, others, limit, library, threads, what, median, high, _, raw = row[:12]
    key = (limit, re.sub(r", \d+ bytes|, [\d.]+ GB/s", "", what), library, build, where, threads)
    runs[key].append((float(others), float(median), float(high), float(raw)))
for key, rounds in sorted(runs.items()):
    kept = sorted(rounds)[:3]
    high = sorted(r[2] for r in kept)
    raw = kept[0][3]
    verdict = "-" if raw == 0 else "within" if high[1] <= raw else "OVER"
    print(*key, f"{statistics.median(r[1] for r in kept):.1f}", f"{high[1]:.1f}", f"{high[0]:.1f}..{high[-1]:.1f}",
          f"{raw:.1f}", verdict, "/".join(f"{r[0]:.1f}" for r in kept), sep="\t")

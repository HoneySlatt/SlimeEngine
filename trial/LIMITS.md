# M7.0b, the trial: its limits, written before its runs

This branch is never merged. Written on 2026-12-25 from
[`docs/minutes-of-play.md`](../docs/minutes-of-play.md#the-limits-that-come-out), before any run and
before any code of the trial. What changes here afterwards is added below, dated, never rewritten.

## How a time is read

- The minutes give each limit on the Ryzen 7 5800X. The measuring machine is a Ryzen 7 7800X3D: a new
  benchmark of the CPU passes there once multiplied by **1.66** (ADR-0335). The column *raw* is the
  limit divided by 1.66: a time read off the measuring machine passes at or under it.
- **What is judged is the 99th percentile** of a run's samples, the median of three runs of it; the
  median is given beside it. A frame is lost by its worst step, not by its middle one.
- Each run is made twice: on the whole machine, and pinned to 4 of its cores (`taskset`), which stands
  for the handheld tier's count of cores. The minutes' figures already count that tier's cores as half
  as fast. The last cache stays 96 MB when pinned, against 4 MB on the Steam Deck: a pinned run says
  nothing of a small cache, which is why a world larger than 96 MB is run too.
- A step is judged on **one thread**, since a game alone fills one (the minutes' assumption); on every
  core it is given beside, as a margin.

## The limits

| # | What | The trial's world | 5800X | Raw |
|---|---|---|---|---|
| L1 | A step, a large world | ~8 MB of a game's state and 20,000 bodies, 2,000 awake | 2.2 ms | 1.33 ms |
| L2 | A step, a million things | 128 MB in dense arrays, 100,000 that move, a share of the others looked at | 1.9 ms | 1.14 ms |
| L3 | A step, while time runs faster | ~2 MB, 5,000 bodies, 200 awake | 0.9 ms | 0.54 ms |
| L4 | A step, a small world, its copy included | ~100 kB, two jointed bodies led by clips, 20 loose ones | 0.3 ms | 0.18 ms |
| L5 | Put back, eight steps run again, then the present one, copies included | the same | 2.9 ms | 1.75 ms |
| L6 | One body run again alone, a step | the shooter's: 10 players, 200 thrown things, a map | 0.09 ms | 0.054 ms |
| L7 | A copy, a small world | that of L4 | 0.03 ms | 0.018 ms |
| L8 | A copy, for a try among thousands | ~1 MB | 0.1 ms | 0.060 ms |
| L9 | A copy, a large world, out of the cache | that of L1 | 0.8 ms, 10 GB/s | 0.48 ms, 16.6 GB/s |
| L10 | A copy of what changed, a million things | that of L2 | 1.67 ms | 1.0 ms |
| L11 | Put back, a small world | that of L4 | 0.05 ms | 0.030 ms |
| L12 | Put back, a large world, out of the cache | that of L1 | 25 ms | 15 ms |
| L13 | Loose bodies for the image alone, a frame | 1,000 awake, against L1's walls | 0.8 ms | 0.48 ms |
| L14 | A sub-step of a car, among 31 | the car's code, on the library's static track | 7 µs | 4.2 µs |
| L15 | A sub-step of a car, alone in its world | the same; and the car in a faster world of the library | 13 µs | 7.8 µs |
| L16 | Memory of a copy, a small world, ~30 kept | that of L8 | 1 MB each | the same |
| L17 | Memory of a copy, a large world, ~10 kept | that of L1 | 8 MB each | the same |

Set here, since the minutes give no figure:

- **L10** is a tenth of the modest tier's frame of 16.7 ms, as the minutes give a large world's copy.
- **The library's share.** L1, L3 and L4 hold the whole step: the game's rules, its state and the
  physics. The trial has no game. A library that takes **more than half** of a limit alone is reported
  as over its share, though within the limit.
- **L6, a body that rests on physics.** Setting the others where they stood counts in the time.

## The questions, and what counts as yes

Each is asked of Rapier and of Jolt apart, unless it says otherwise.

| # | Question | Yes, when |
|---|---|---|
| Q1 | Does one step hold a car's fast group, on the library's static track? | 17 sub-steps in a step of 1/60 s, 1,020 a second, within L15; the car stays within 10 cm of the same car at 16 times the rate after a lap's 10 s driven under grip; no NaN, no wheel through the track |
| Q2 | Does the same car hold in a second, faster world of the library? | The same, within L15 for each sub-step of the whole fast world |
| Q3 | Does the car meet the rest of the world once a step without harm? | It pushes loose bodies and stops against a wall at 83 m/s without passing through it |
| Q4 | Can a body of jointed parts follow a clip within the step? | Standing and walking on the spot: each part within 5 cm and 10 degrees of the clip of the same step, 95 % of the time |
| Q5 | Struck, does it give way and rise? | A blow moves the part struck at least 10 cm from the clip; the body is within Q4's bounds again at most 2 s after it starts to rise; nothing explodes, no joint opens by over 2 cm once it has risen |
| Q6 | Is a copy exact, a body added since? | Copied at step N, a body added at N+2, run to N+8, put back, run again with the same addition: the hash of each of the eight steps is the same; run again without it: the same as a run that never had it |
| Q7 | Eight steps again within a frame? | L5 |
| Q8 | Does a body at a fifth of its neighbours' time keep its own path? | Falling, bouncing and sliding alone, it is within 1 cm of the body at full speed, read at the same moment of its own time |
| Q9 | Is it struck by a fast one without breaking the rules? | What the slow body and the fast one do after the blow is told in figures by two ways of slowing; yes when one way keeps the momentum within 5 % and sends the slow body, in its own time, as a full-speed one would go |
| Q10 | Can two bodies be held for some steps? | Held 6 steps at the blow and let go, they go on with the bits that they would have had without the hold, alone; the others are not disturbed |
| Q11 | Kept in the air by its own pull? | Its height stays within 1 cm of the closed form over 60 steps; the others' pull is unchanged; "down" of each body's own too |
| Q12 | One body put back and run again alone? | 13 steps, the others set at each step where they stood: the same bits as the first run when it touches none of them, within 5 cm when it does; L6 |
| Q13 | Loose bodies out of the copied world, against the same walls? | The main world's hash does not change with them; L13; the walls are not held twice in memory |
| Q14 | A step, a copy, a restore, on ~8 MB and on a million things? | L1, L2, L9, L10, L12 |
| Q15 | The same hash on one thread and on every core? | At each of 600 steps, in every scene |
| Q16 | The same hash at 40 and at 240 frames a second? | At each step, the same presses given at the same steps; and with the presses read when a frame falls, what differs is told |
| Q17 | The same hash after a restore? | Q6, in every scene |
| Q18 | One system on every core, against one thread? | The same hash, its deferred changes included; at least 4 times faster on 8 cores and 2.5 times on 4, on the million things |
| Q19 | Free flight? | A ship at 3,000 m/s over 10 s: within 1 cm of the closed form; a wall 1 m thick struck at 300 m/s is not passed through |
| Q20 | Walking inside a moving vehicle? | A walker on a truck that starts, turns and brakes: standing still, slides under 1 cm in 10 s; walking, arrives within 5 cm of the same walk in a truck at rest |
| Q21 | 2D? | A box led exactly, neither bounced nor pushed, stops at a wall within 0.001 of a unit and rides a lift; 300 awake bodies within a step of 5.8 ms on a processor of 2015, counted here as 3 times slower than the 5800X: 1.9 ms, raw 1.16 ms |
| Q22 | Double precision? | The scene of L4 set at 10 km, 1,000 km and 10⁷ km from the origin: within 1 mm of itself at the origin after 60 steps; what it costs against single precision |

A question whose answer is no says for which library and which case. Q15 to Q17 are answered on one
build and one platform: Windows waits for CI.

## The runs

- 60 steps a second. Three runs of each measure, each on a new process. Every run has a cap on its
  memory (`ulimit -v`).
- Both libraries are built with the same optimisation and the same instructions, and in the mode that
  each names for the same bits everywhere, since that is what the roadmap asks; what this mode costs is
  measured beside it.
- The trial needs no window and no GPU. The clips, the bodies and the track are made in code.

## Changed since, dated

**2026-12-25, while the trial was written, before any timed run.** No limit and no question above
changed. The scenes did, where the first version tested itself and not the libraries:

- **The car's script** steers three times less (0.012 rad at most, from 0.035): the first one slid,
  and Q1 asks for ten seconds *under grip*. The crates stand further along the track.
- **The jointed body's motors.** Both libraries size a joint's motor by the two parts it joins; a hip
  carries a leg, some forty times more. Each joint's frequency is raised by the root of that ratio, so
  that the chain answers at 9 Hz. A joint's target is read where each library's solver wants it: at
  the step's start for Jolt, at its middle for Rapier, which cuts a step in four.
- **It is held at the pelvis and the chest**, by 1,000 N each: held by the pelvis alone, it did not
  stand up in either library. It counts as struck when a part is 12 cm from the clip, or when its
  trunk leaves the clip by 0.5 m/s.
- **The walker** moves before the step with Jolt, which reads the ground's speed where the walker
  stands, and after it with Rapier. The trial itself carries Rapier's walker along with the ground:
  the library's own way of doing it left the walker 54 m behind the truck.
- **Q1's reference for Jolt** is also taken from Rapier's rays: at 16 times the rate, four of Jolt's
  rays missed a ground that is there, and its own reference is off for it. Both figures are given.
- **L8 and L16** are timed on a world of their own of about 1 MB; Q21 is asked of Jolt too, its
  bodies held to a plane.

**2026-12-25, the timed runs.** Taken once, from 03:54 to 04:01, the other sessions paused: three rounds
of every measure, in `times.tsv`, each line with the cores that other programs used meanwhile (1.9 at
most). `take-times.py` made them; `answers.txt` holds the answers that need no clock.

**2026-12-25, after the closing review, before the second timed runs.** The review found that five answers
came from the trial and not from the libraries. No limit changed. What did:

- **Jolt's copy** is written straight into the copy's memory, where the trial's layer wrote it in a buffer
  that grew, then copied it; a copy that has grown keeps a quarter of room more. Jolt is compiled
  without the flags that Nix's compiler adds to harden a program, which Rust's code never had.
- **Rapier on one thread** is built without its threads: with them, a pool of one thread takes each step from
  the caller, which waits.
- **Both** are linked as the engine's games ship: one unit of code for each crate, optimised together.
- **The build without the same bits** gives Rapier its wide instructions, which that mode forbids.
- **A wheel's ray that finds nothing** is cast again a millimetre aside: Jolt loses one in some 160,000, on
  the edge between two triangles. How many is told.
- **Q2's reference** is also taken in double precision for Rapier in single, whose own finest run drifts by
  its rounding. Both figures are given; the second is judged.
- **Q11** is judged on the body's own "down" too, as the question says: it was left out.
- **Q12** is asked 300 times, from 22.
- **Q22** is asked at a hundred more places, from 1 m to 1,000 km: three said nothing of a heap that a
  rounding tips.
- **Q14 and L10:** the million things are put back and run again, the step's number with them; the copy of what
  three steps change is timed too, the most that a frame of that game holds.
- **L13's** loose bodies are all moved by forces: a sixth of them were led.
- **The trial's layer over Jolt** asks for its own optimisation: it had it only from the flags removed above.

**2026-12-25, how the second times are taken.** The other sessions work meanwhile: no pause was asked.
Five rounds, and of each measure the three whose machine was the least loaded, chosen on the load alone
(`sum-times.py`). They give an idea; they are no reference, and a limit missed or held by little is
not settled.
`times.tsv` holds them, taken from 05:45 to 06:03. `times-first.tsv` holds the first ones, on a quiet machine: they
still speak for what the corrections do not touch, the million things and Rapier on several threads, and
for Jolt on several threads they err on the slow side.

`review/` holds the closing review's own probes and what they gave: the car at the wall, the allocations of
a copy, Q12 from thousands of starts, Rapier called from inside its pool, and Jolt with the gyroscopic
force, which it leaves out unless asked and which this trial never asked for.

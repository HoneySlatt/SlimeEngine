# 0370. A list of bones, a face's intents and controls, and the file of a performance

- Status: Accepted
- Date: 2026-12-25

## Context

[ADR-0347](0347-one-performance-system-for-every-style-characters-made-in-blender-acted-and-retouched-in-the-engine.md)
leaves to this design session the skeleton and the face's controls that a game's characters share,
before a file names them. What it decided stands: one performance system for every style, tracks by
layer, faces named by intent then by anatomy, what a hand corrected kept.

The survey of 2026-12-25 found that the open format of avatars VRM 1.0 and two widely used engines
agree on 55 bones of a person; that ARKit's
52 values are the most common face, made to copy a real one; and that studios put controls near the
muscles under simpler ones.

## Decision

The owner's decisions of 2026-12-25; the lines marked *settled* are the design session's.

### The skeleton

**A list of 55 named bones, and a root, that a person has or maps its own onto.** The names are VRM
1.0's. Fifteen are required: hips, spine, head, and on each side the upper and lower leg, the foot, the
upper and lower arm and the hand. A character keeps its own skeleton, with any bones beside: a tail, a
cape, ears. The editor proposes the map from the names, and a person corrects it.

**Another kind of body has its own list,** a horse's or a bird's, written when a game needs it; Stage 7
ships the person's alone. A body may follow no list: its clips are its own.

*Settled:*

- At rest, a listed bone's +Y points to its child, and it bends about +X. A listed bone maps to one or
  several of the character's.
- A clip names listed bones by the list, others by their own names, with their former ones kept.
- A channel holds a rotation, a translation, a scale by axis that children do not inherit, or a choice
  of image. Its keys are held, linear or curved: a pose held at 12 images a second stays so.
- A clip says whether its travel follows the height of the hips, and to which pose it adds, if it adds.
- It never moves the eyes and the jaw of the list, which gaze and face hold.
- Contacts of feet and hands, and events, are written beside the source, not in the cooked clip.

### The face

**Intents above, controls named after the muscles below,** each character mapping them to its bones,
shapes, textures, drawn mouths or shadows, and adding its own.

- **Intents:** joy, anger, sadness, fear, surprise, disgust, calm; the 15 mouths of speech; blinking.
- **The gaze is apart,** a point or a direction, never a shape.
- **61 controls,** in which 44 of ARKit's 52 have their place, the other eight being looks:

| Part | On each side | Whole | Count |
|---|---|---|---|
| Brows | lower, pinch, raise inner, raise outer | | 8 |
| Eyes | close, squint, widen, pupil | | 8 |
| Nose | wrinkle, flare the nostril | | 4 |
| Cheeks | puff, suck in, raise | | 6 |
| Jaw | | open, forward, left, right, clench | 5 |
| Lips | smile, frown, dimple, stretch, press, raise the upper, lower the lower | close, funnel, pucker, left, right, roll upper, roll lower, shrug upper, shrug lower | 23 |
| Tongue | | out, up, sideways, curl | 4 |
| Neck | tighten | swallow | 3 |

*Settled:*

- An intent says what it does to speech, blinking and gaze: keeps, weakens or replaces each.
- A character fills what it has. A control of its own names the common one that plays where it is
  missing.
- Where a face is drawn, the character's map turns values into one choice, held a least time.

### The file of a performance

**One file for a scene,** with all its actors, one or several, and the place that they share: a hand on a
shoulder stays there when one of the two is corrected.

- **A gesture hangs on a mark,** a word, a contact, a pause, at a distance in seconds. The voice recorded
  again more slowly carries the gestures with it. The editor shows seconds too.
- **What a hand corrected is a layer of its own** over what was generated: hidden, compared, or kept while
  what is under it is made again.
- **A correction whose mark is gone is set aside and shown,** never placed at random.
- Its tracks hold values that add, choices that exclude each other, or events.

## Alternatives considered

- **One skeleton for everyone:** nothing to map. But bodies unlike it bend badly, and each character
  from elsewhere is made again in Blender. **A skeleton for each, no list:** a clip serves one body.
- **ARKit's 52 as they are:** common, many tools. But made to copy a real face, without nostrils, pupils
  or neck, and poor for drawn ones. **Free names for each character:** a scene serves one face.
- **A file for each character:** simple, a laugh used alone. But a hold between two slips as soon as one
  is corrected; a scene of one actor serves the laugh. **A scene laid out in seconds:** familiar, but
  every correction after a change of pace is wrong.

## Consequences

- A clip passes from body to body. Between two that differ much, hands that should meet are corrected.
- A realistic face takes the most work to fill; a character may fill a part.
- Tools that know VRM or ARKit are read by a table of names.

## Validation and reconsideration

Read in the published sources of VRM, of those two engines and of ARKit. Nothing was animated: Stage 7 ends with
two unlike heads that play one performance, which tries it. Before the first shipped game, a name of
these lists may still change.

# 0376. One bar for the window and its program; the mark of agents folded in it

- Status: Accepted; supersedes in part
  [0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md)
  (what the bar holds, and its height) and
  [0360](0360-the-person-chooses-look-or-act-a-lowering-kept-with-the-grant-a-detach-for-the-run-the-played-game-follows.md)
  (where the mark stands, what it shows before a press, and what waits as it opens)
- Date: 2026-12-25

## Context

Where the platform draws no bar, on Windows and under compositors such as GNOME's, uwui draws one in a
frame of its own: the title, the buttons, the place that moves the window (ADR-0326). The editor has a bar
too, with its menus and Play. The two, one above the other, take 82 logical pixels from the level, and
the first holds a title that the person knows. ADR-0326 refused that *the application places the bar*,
since one that forgets it has none, and is to be reconsidered if the editor's bar moves into the window's.

The mark of agents ([ADR-0321](0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md),
ADR-0360) lies over the window's content with every control in sight: for each agent a name, *Look*, *Act*,
*Detach* and *Forget this agent*. In the editor, it covers a tile, and reads as a part of nothing.

## Decision

The owner's decisions of 2026-12-25, first for the editor; both are general, and uwui's.

**uwui keeps the bar; the program fills its free place.** The bar, its buttons, its edges and its moves stay
in uwui's frame, as ADR-0326 has them, so that no program can be without them. A program may give what
stands in the bar, between its start and the buttons, and the bar's height with it:

- one that gives nothing keeps today's bar, its title in the middle, 36 logical pixels high;
- a point on a control of the program is the interface's; anywhere else in the bar, it is the caption's,
  which moves the window, maximizes it at a double press and opens its menu at a secondary one;
- uwui keeps a part of the caption beside its buttons, which the program cannot cover, so that a window can
  always be moved;
- the program's controls belong to its interface: Tab and F6 reach them, a modal root stops them. The
  window's buttons are reached by neither and stopped by nothing, as before;
- in full screen, the window's buttons go, and what the program gave stays.

**Where the platform draws the bar**, uwui draws none, and what the program gave stands at the top of its
content: the program writes one bar and does not ask which case it is in. On macOS the menus go to the
system's bar once uwui puts a program's own commands there
([ADR-0361](0361-an-application-without-a-window-on-macos-alone-its-usual-menus-the-systems-full-screen.md));
until then one button of the bar holds them. Whether the rest shares the place of the system's three buttons
is settled with macOS's own milestone.

**The mark is one button, folded.** It shows nothing while no agent is attached; for one agent, its name and
what it does, *looks*, *acts* or *asks to act*; for several, their number, or the name of the one that asks. A
press opens a panel: a row for each agent, with the same controls and the same words as ADR-0360. To
detach takes two presses where it took one.

- **A program may reserve the mark's place**, in its bar for the editor. The mark stays uwui's, the person's
  alone, out of agents' captures and actions. Where the place reserved does not show it whole, uwui stands
  it over the content, as before: no program hides who is attached.
- **What waits:** *Act* waits half a second as the panel opens, as the window takes the focus, and as rows
  change. *Look*, *Detach* and *Forget this agent* do not wait for the panel to open, since the person has
  just opened it and it opens away from the pointer; they wait only where a change of the rows moved them.

The mark names each agent attached, the one of the editor's own tile
([ADR-0375](0375-agents-spoken-to-in-the-editor-five-used-as-they-are-any-other-by-acp-the-engines-own-later.md))
among them.

The prompt that asks for an agent keeps ADR-0360's order and words. It and the mark are drawn with the values
of the look, colours, sizes, radii and spaces, as more tokens beside those of
[ADR-0336](0336-m6d9a3a2c2b-the-persons-roots-drawn-apart-one-consent-for-both-hosts-in-the-looks-colors.md),
whose guard stays whole: no rule of the program's but its fonts reaches them, so that none hides or fades the
question.

**Until uwui does this**, the editor keeps two bars, and the mark where it is.

## Alternatives considered

- **Two bars for good:** nothing to build, but 36 pixels of a window for a title, where the editors of today
  have none.
- **The program draws the whole bar**, buttons included: free, but each program answers for Snap Layouts, the
  buttons' order and a finger that moves the window, and one that forgets has no bar.
- **The menus alone in the window's bar**, Play in a second one: what is used most is the farthest away.
- **The mark as it is**, its place alone reserved: five controls for each agent in the bar.
- **A mark that shows *Detach* beside the name:** one press to take an agent away, but the owner asked what
  the button was for: it speaks of a rare act at every moment.

## Consequences

- Asked of uwui in [`uwui-needs.md`](../uwui-needs.md); uwui's plan says when. Slatty, Opium and Pluto's client
  on uwui may use the same place.
- ADR-0326's kinds of a point do not change: Windows' `WM_NCHITTEST` reads them as before.
- The mark's tests of ADR-0360 gain the press that opens its panel.

## Validation and reconsideration

- Drawn in the [mock-ups](../mockups/editor/README.md): no agent, one, several, one that asks. Nothing was tried
  in uwui.
- Reconsidered if people let an agent stay attached for want of seeing the button.

# Where this version is, and what comes next

As of 26 December 2026. [FORK.md](FORK.md) says what is different and where it is in the code, [DESIGN.md](DESIGN.md) which rules hold. This page is about the
work itself: what has been done lately, what is known not to be finished, and the next steps. Bring it up to date with every larger change.

## Where we are

Everything of the original up to 0.6.0 is in, and on top of that, newest first:

| Change | State |
|---|---|
| Each screen can have its own pills, in its own order and at its own sides, and has its own tray icons | In daily use |
| The arrow opens the tray icons in a card of its own; a folder of the bar opens where it was clicked; Start slides over instead of hiding a pill | In daily use |
| Tray icons that programs do not send again are remembered, or found at Explorer | In daily use. What happens after signing in is still to be seen |
| The rim of the Start pill rises under the pointer; no dead places in pills | In daily use |
| Searching folds the phone and the notifications away | In daily use |
| All apps in folders and letters, folders in Start as cards, pins to drag, running apps step out of folders on the bar | In daily use |
| A click anywhere closes what is open; the hidden bar waits a second after that | In daily use |
| Folders on the bar, Start and notifications in one panel with the phone, things that open like a drop | In daily use |
| Glass that is clear at the edge and bends what is behind it, live, HDR included | In daily use |

## Known, and not finished

- **Tray icons Smooth has never been told about:** the icon is shown, but a click can only open its program, and there is no menu. Once the program sends it by itself,
  that is known for good.
- **Not tried live:** full-screen games, input methods, WPA3 and the volume gesture of a touchpad from 0.6.0; giving folders back from Arke to Explorer; the clear
  edge after the graphics driver was reset.
- **All apps** follows the folders that installers made. Vendors that make none stand under their letter, and there are no groups by purpose.
- While something is open, the wheel does not scroll the windows behind.

## Next steps

### 1. The look of rust-glass, as a version of its own to try

Wanted: a clear lens over the app that is pointed at, gliding from icon to icon and stretching on the way, as the tab bar of
[rust-glass](https://github.com/MasterKPG/rust-glass) (MIT or Apache-2.0) does it. Edges that part colours, and its frost. Later the same lens on the app in use. It
should show what such a version costs; the one in daily use stays as it is meanwhile.

**Tried so far**, off screen with the real code of rust-glass 0.5.0: the lens over a row of 15 app icons looks as it should. On an RTX 5090 at scale 1.625, every
frame drawn in full:

| Picture | Graphics per frame | Private memory |
|---|---|---|
| The apps alone, 1500 × 260 | 0.12 ms | 163 MB |
| A bar with seven pills, 5120 × 200 | 0.13 ms | 161 MB |
| The same with a large panel, 5120 × 1400 | 0.25 ms | 418 MB |

Smooth itself takes about 50 MB. Most of the difference is graphics memory.

**The hard part** is what the lens looks through. rust-glass only bends what is drawn in its own window. The way in, without recording the screen: the live scene of
the windows behind the bar is there already (`compose/behind.rs`), and `GraphicsCaptureItem::CreateFromVisual` makes a texture of it, as `capture.rs` and `pace.rs`
do. How much that costs on a real bar, and how late the picture is, has to be measured first.

**In this order:**

1. The live scene as a texture, on the real bar: its delay and cost. If either is too much, stop here and think again.
2. The apps pill with frost, edge and lens from that texture, in a trial copy.
3. The other pills and the panels.
4. The lens at rest on the app in use.

**GPUI** is left out at first. It draws a whole window by itself, as rust-glass does, has no glass that bends, and would mean writing every panel again. Arke, which
is made with it, takes about 110 MB in its main process.

### 2. Arke in the same look

Whether the file manager stays the official one or becomes a copy with this look is open. A look at how far its own settings go comes first. What speaks against a
copy is work with nearly every release of Arke.

### 3. Always

- On the first day of new work, look at what the original has changed (`git fetch upstream`).
- Explorer stays within reach, whatever opens folders.

## How a change is made

1. In a worktree, built into a folder of its own: the program in use cannot be overwritten.
2. Looked at off screen first, as a picture or a recording of the real surfaces. For anything that follows the pointer, record it with a pointer that never stops:
   one that jumps three times hides what goes wrong.
3. Numbers instead of a glance, where something should stand still, fade evenly or cost nothing.
4. `fmt`, `clippy` and all tests. Then it is tried live, and only then committed.
5. The program before is kept beside the new one, in `target/before-…`.

# Where this version is, and what comes next

As of 29 December 2026. [FORK.md](FORK.md) says what is different and where it is in the code, [DESIGN.md](DESIGN.md) which rules hold. This page is about the
work itself: what has been done lately, what is known not to be finished, and the next steps. Bring it up to date with every larger change.

## Where we are

The original is in up to 0.7.1, except for what [FORK.md](FORK.md) lists as left out, and on top of that, newest first:

| Change | State |
|---|---|
| Everything of 0.7.1 that goes with ours, and one pill for the whole bar | New in daily use. Touch, right-to-left languages and ARM64 were not tried on a real device |
| Glass that adjusts itself to the graphics card and is drawn once per refresh, less work everywhere else, a switch for the effects | New in daily use. On a small chip it was only tried with one that is pretended |
| The tray icon of the NVIDIA settings answers from the start | New. Seen from one of its two services only |
| Liquid glass everywhere, in both themes, and a drop that glides over the bar | In daily use |
| Each screen can have its own pills, in its own order and at its own sides, and has its own tray icons | In daily use |
| The arrow opens the tray icons in a card of its own; a folder of the bar opens where it was clicked; Start slides over instead of hiding a pill | In daily use |
| Tray icons that programs do not send again are remembered, or found at Explorer | In daily use. What happens after signing in is still to be seen |
| The rim of the Start pill rises under the pointer; no dead places in pills | In daily use |
| Searching folds the phone and the notifications away | In daily use |
| All apps in folders and letters, folders in Start as cards, pins to drag, running apps step out of folders on the bar | In daily use |
| A click anywhere closes what is open; the hidden bar waits a second after that | In daily use |
| Folders on the bar, Start and notifications in one panel with the phone, things that open like a drop | In daily use |
| Glass that is clear at the edge and bends what is behind it, live, HDR included | In daily use |
| Lens with one click | Lens has its first release. Fetching it and checking its signature was tried with that; the button on a computer without Lens was not |
| Lens and Arke in the accent colour | Tried live and good |
| The glass behind the windows of the official Arke | Tried live for a short time |
| Lens, our own version of Arke, with the glass inside its windows | In daily use, and published |

## Known, and not finished

- **Tray icons Smooth has never been told about:** the icon is shown, but a click can only open its program, and there is no menu. Once the program sends it by itself,
  that is known for good.
- **Not tried live:** full-screen games, input methods, WPA3 and the volume gesture of a touchpad from 0.6.0; the bar after the screens were off, a game next to the bar, and login codes from 0.6.1; giving folders back from Arke to Explorer; the clear
  edge after the graphics driver was reset.
- **All apps** follows the folders that installers made. Vendors that make none stand under their letter, and there are no groups by purpose.
- While something is open, the wheel does not scroll the windows behind.

## Next steps

### 1. The liquid glass

Everything has it, see [DESIGN.md](DESIGN.md). Still to do or to see:

- HDR video behind it was tried live and is good. Still to try: a laptop with a small chip, 60 and 120 Hz, the second monitor for a day, a driver reset. Its memory over many hours.
- Menus and settings keep the plain highlight, on purpose.

### 2. Lens

It is published, updates itself, and is what one click brings. For the official Arke there is
the glass behind its windows. Off screen it keeps up with a drag within 2 pixels in 95 of 100 frames. To see live: a real drag, minimizing, snapping, HDR, two windows.
It was decided on 2026-12-27 to have a version of Arke of our own as well, as pure black cannot let anything through from outside: few changes on top of the
official source, taken over anew with each release. It builds without the tools of Microsoft.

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

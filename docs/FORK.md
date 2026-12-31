# Smooth Glass

A personal version of [Smooth](https://github.com/fursonek/smooth) by fursonek, under the same licence (GPL-3.0). It started from 0.5.0, has
nearly everything of the original up to 0.7.1, and goes its own way: one person's taste decides, and the aim is a replacement for Windows Explorer that feels like one thing.

[DESIGN.md](DESIGN.md) says how the program works and which rules hold. This page says what is different here, why, and how to work on it.

## What is different

### The bar

- **Three zones.** Islands are dragged to the left, the middle or the right, and snap to the nearest. An outline shows where.
- **Start pill:** Start, the date and time, the bell. What it has to say (a timer, an event, a code) comes after that. Where Start and Home are one panel, the
  three are one button as well; which part was clicked only decides whether the month is open.
- **One pill for the whole bar** (off at first): from side to side unless you choose otherwise, around the islands, or along the edge. It is drawn like our other glass, sinks and comes back
  as one, and the drops lie in it (`Overlay::unite`, `band_place`). The original has the strip along the edge only, with a plain blur.
- **Pills have no dead places** above and below their buttons (`Overlay::hit`), and the Start pill none between them.
- **Folders among the apps:** drag an app onto another, or onto a folder. A click on the folder closes the row around what is in it, with its middle
  where the folder was, so the pointer is in it already. The other pills stay where they are. A click anywhere else brings the row back. Dragged past the end of an open folder, an app is out of it again. An app in a folder is pinned. There are no folders in folders, and one
  with a single app is none.
- **What runs steps out of its folder** and stands next to it for as long as it runs. With one app left there is no folder, and that one stands there itself. Thin
  lines keep the apps of such a folder apart from the others. They are dragged as one, and among themselves one by one (`groups::cells`, `lines`, `drag`).
- **More apps than fit:** what runs stays on the bar, and the others go behind the button with the dots, the last ones first (`groups::split`). If more runs than
  there is room for, those stay that were used last, so that going back to one that is there moves nothing. Behind the button everything is as on the bar: a
  folder is one tile, and opens on the bar. Dropped onto another app, or onto something on the bar, an app goes into a folder with it. Held between two apps of
  the bar it is on the bar from then on, and the last one there that does not run makes room (`Split::onto_bar`).
- **Status pill:** arrow, pinned tray icons, music, network and sound, in that order. Music folds away 20 seconds after a pause. Its title
  gets less room on a narrow screen.
- **The weather is in the Start pill**, between the time and the bell, and under the time in the panel. There it is one line, and a click opens the forecast.
- **Processor and memory** share an island, and **graphics card and its memory** have one.
- The **apps** are as tall as the Start pill.
- **Show desktop** (off at first, as in the original) is an island like the others. Its place is the right end, so it is in the corner until it is dragged away
  (`Island::home`).
- **Each screen can have its own pills.** The main screen decides, and the others follow it. The first pill that is dragged on another screen, or changed for it
  under *Settings → Islands*, gives that screen its own arrangement: which pills, in what order, at which side. It has a button to go back.
- **The volume shows next to the music**, right of the song, or in the same place without one. Start and the time stay as they are. With the bar hidden, the pill
  with the music comes out for it, alone or beside a notification. The wheel changes the volume on that pill, but not over its tray icons, and no longer on Start.
- **The bar hides by itself on one screen and stays on another**, as set for each in the settings of the bar. A change for one never changes the others.
- **A pill that came out alone keeps the edge below it.** With the bar hidden, the pointer at the edge brings it up, but not over a notification or the music, or
  right beside them: whoever aims at the button there does not want the rest (`Overlay::taken`).
- **Tray icons are pinned, hidden and sorted for each screen alone.** A new screen begins like the main one; after the first change none of them follows another.
- No island rises under the pointer, and none casts a shadow. App icons still grow.
- The **Start pill** has a soft rim in the accent colour along its lowest third, with a faint glow that stays close. Under the pointer it rises to the
  middle and gets stronger (`Glass::glow` and `warm`, numbers in `glass::rim`). It fades as the pill becomes a panel. A line that ran around it was tried
  and dropped: at rest it should not move.
- **While something is open, a click anywhere else closes it** and does nothing more: on the desktop, on another window, on another screen, between the
  icons of a pill. An invisible window takes it (`win::guard`). Not for previews, the settings and the switcher, and not over a video in full screen on
  another screen.
- A bar that hides stays one second after something of it was closed (`overlay::Stay`).
- **One click brings a window on top.** Windows can give a window the keyboard and leave it under the one from before. So Smooth looks three times in
  the half second after a click, and lifts it if it has to (`tasks::help`, `App::see_to_it`). An app that is covered comes up instead of being put
  away. The idea comes from a proposal by Aluokaking to the original (fursonek/smooth 1994); the code is our own.

### Panels

One rule for all: **they grow out of their pill, what was clicked is shown whole, the rest in short, and the height stays the same.** Something that
opens lies over its neighbours instead of making the panel taller, and it slides.

| Clicked | Panel |
|---|---|
| Bell | A long list of notifications, one week of the calendar |
| Time | The whole month over most of that list, and more of the day |
| Weather | The forecast under the time. The list slides down and is shorter, the calendar is one week |
| Music, network and sound | Quick settings, with the player if there is something to play |
| Win+N | The same as the bell |
| Arrow | The tray icons that are not on the bar, in a small card above the arrow |

- In the whole player, the title leads to the program that plays. So does the cover.
- **Start and Home are one panel**, with a line between them, where the screen has room. It keeps its size with the month open. While something is typed
  into the search, the sides fold away, and the middle stays where it is (`hub::tucked`). On a narrower
  screen Start gets fewer columns, and below that they are two panels again. *Settings → Bar → Start and notifications together* turns it off.
- **A folder in Start** opens as a card over the page, out of its tile. A click beside it closes only the card. Its name is changed right there.
- **Pins are dragged** with their picture on the pointer, and the others make room; those that change rows fade over instead of crossing the others. Held for a
  moment over the middle of another one, both go into a folder; dropped beside the open card, an app is out of that folder.
- **All apps** are in order: first the folders that installers made in the Start menu, with *Games* for everything from stores and *Windows tools* for what
  comes with Windows, then the rest by first letters. A folder with one app is none. What only removes a program is left out; searching still finds it.
  Names take two lines, because long ones that begin alike look the same in one.
- **The phone** stands on the left of it: what Phone Link shows beside the Start of Windows. Phone Link writes that into a file, which is read when the panel
  opens, and never kept. A click opens only addresses of Phone Link and of the settings.
- **A panel makes the pills slide over** as far as there is room for all of them, instead of pushing the outermost off the screen (`make_room` in `core/layout.rs`).
- What opens runs like a drop: first to the sides, then up, and rounder on the way. Menus run out of the place that was clicked. Pills do not melt into each other:
  the shape of the glass is a rounded rectangle, and cannot have a neck.
- The timer and *Focus* are under the calendar. *Do not disturb* and *Clear all* are above the notifications.
- The arrow opens a card of its own, a small grid like the folders in Start, and the status pill keeps its size. Icons are dragged between the card and the
  bar to pin them or take them down, and within either to sort them.
- With the card closed, icons are sorted on the bar itself, and one dropped on the arrow is put away. Any other part of the pill still moves the pill.

### Glass

Black and see-through: over black it is black, and only its rim is left. Everything behind it is live, never a still picture, and may be a video.

- **Pills and panels** are clear glass with a black tint that bends what is behind it all around the edge and parts the colours there. Pills are a little
  blurred, by about a fifth of what frost would be. Panels are frosted so softly that nothing behind them can be made out, and a quarter of the light comes
  through. Neither is blurred at the edge, and the blur sets in slowly, over a long way. Grey frost was tried, and was too grey over black.
- **Tiles, fields, sliders and switches** are only a fine edge on the glass, without grey plates. What is on is lit purple from below, like the Start pill.
- **A drop of clear glass** is over what the pointer is on, everywhere on the bar and on its panels, in Start and in the tray card, instead of a highlight.
  A box that is one button gets it around all of it, like the weather with its forecast. It glides from one thing to the next, stretches on the
  way, and magnifies what is in it: a rounded square on icons, as wide as the part on others, and around the whole pill if that is one button. Such a pill
  grows with it, so both look like one larger drop, and the purple light of the Start pill is on the edge of that.
- **A round drop rests on the app in use**, with purple light from below in place of the mark under that app. When the other drop comes to it, the two flow
  together, and when it goes on they part again, with a neck between them on the way. Another app in use: it glides there.
- **On its way a drop bends much, at rest little** (`stirred`, `CALM` in `liquid.rs`), so that what it stands on can be seen as it is.
- **In the Start pill** a light from the lower edge goes along with the pointer, under the text, as the drop is around all of it and does not say what a click will open.
- Labels and previews stay clear of it. It lets go while something is dragged.
- **Menus, tips, the settings and folder cards in Start** are the same glass as panels, and show what of ours is below them. On menus, tips and folder cards all of the blur is there
  right behind the edge: their words begin near it, and the icons below would show between them.
- **The light theme** bends in the same way, with a slight white frost (63 % white) instead of the black. Over something black that is grey, which cannot be helped.
- **A window taken from its preview** is a card of the same glass, and the place it will go to is a rim lit from below that stays with the pointer.
- **It adjusts itself.** If the graphics card cannot keep up, the glass is drawn more simply, and on small chips only blurred, so that movements stay smooth. Under
  *Settings → Appearance* it can be fixed at the best or the simple one (*Quality*), or the bending and the drops can be switched off (*Glass effects*).
- There is no setting for the tint any more: it had nothing left to change.

### Windows

- **Started from a terminal, Smooth belongs to nobody** (`guard::let_go`). A terminal that is closed may end everything that was started from it, and the program was gone
  without a trace; only its guard was safe from that.
- **Start folders** are read from Windows' own Start, once.
- **Do not disturb** is Smooth's own and leaves Windows alone, so banners can show here and not there. *Together with Windows* in the settings makes it one switch for both.
- **Clear all** removes every notification from Windows as well, one by one. `ClearNotifications` does nothing for a program that is not a package.
- **Files in Start** are found by Everything, Lens or Windows, as chosen in the settings. Where the chosen one is missing, Windows does it.
- **No tray icon is missed.** Some programs do not send theirs again when they are asked, or cannot be asked because they run as administrator. Smooth remembers
  them from one run to the next, and after signing in it finds the ones that Explorer has and it has not.
- **Tray icons** are told when they are pointed at, so a program can show a window of its own, as System Informer does. It is kept clear
  of the bar and of the card with the icons (`tray::stand`, `tray::appeared`), also where space is reserved for the bar.
- **Covers** that belong to another video are not shown while a browser is late with the right one.
- **Folders** open in [Lens](https://github.com/pmwork-personal/smooth-lens) if it is there and answers, and in Explorer otherwise. Lens is our own version of
  [Arke](https://github.com/Koimsurai/Arke), a separate project under AGPL-3.0. The official Arke works too, but where both are there, Lens does it. *Open Windows Explorer*, in the
  menu of the time, always leads to the real one.
- **Lens with one click**, in the welcome screen and under Settings → General → Folders. It is the installer from its page, for this account only, and it runs only if the
  signature is right for that file and version (`KEY` in `core/arke.rs`). It updates itself, and is removed like any app.
- **The accent colour** goes to Lens while it runs: it says on its windows what they are like (`ArkeSeeThrough`), and hears the colour the same way (`SmoothAccent`). For the official Arke
  only `accent` in its settings changes, and only while none of its windows is open: it reads them when it starts, so it ends for a moment and comes back. Switched off, it gets its own colour back.
- **The glass** is inside the windows of Lens: the finished picture of it (`Liquid::sheet_of`) is a layer right under what Lens draws, so it goes with the window in everything.
- **Glass behind the official Arke**, off at first, under Settings → General → Folders. Behind each of its windows is one of ours with the glass of the panels, which hears of every
  move and goes along within it. Mica or Acrylic of that window is off meanwhile, and comes back when the glass goes: when it is switched off, Smooth ends or
  crashes, and while Windows animates the window. With *Pure black* or a solid background in Arke nothing shines through, so there is no glass then. See `platform/arke.rs` and `shell/pane.rs`.
- **Updates** come from the releases of this version, and are installed with a click.
- **Its name** is Smooth Glass wherever people see it (`APP`). The folder with the settings and the entry among what starts with Windows are still called Smooth
  (`KEPT`), as are the program file and the sentences in the languages.

## Where it is in the code

| What | Where |
|---|---|
| Folders of Start | `core/start.rs`, `platform/start.rs` |
| All apps in order | `Shelf` and `list` in `core/start.rs`, `shelves` in `platform/apps.rs`; `probe dump` prints what comes out |
| The tray icons on the bar and in their card | `core/tray.rs`; `icons` in `views/quick.rs`; dragging in `shell/overlay.rs` (`tray_drag`, `hold_tray`) |
| Pointing at tray icons | `platform/tray.rs` (`point`, `leave`, `stand`), `shell/overlay.rs` (`area_of`: popups keep clear of the open panel) |
| Folders of the bar | `core/groups.rs`; `stand` in `core/layout.rs`; `apps` and `inside` in `views/bar.rs`; `drag_app`, `drag_spare` and `drop_app` in `shell/input.rs`; `spare` in `views/widgets.rs`; `What::AppFolder` |
| An open folder of Start, and moving pins | `fold` and `fold_place` in `views/start.rs`, `Slot::Fold`; `PinDrag`, `Page::pins`, `drag_pin` and `drop_pin` in `shell/input.rs` |
| Start and Home together | `views/hub.rs`, `merged` in `shell/app.rs`, the second list (`side`) in `shell/surface.rs` |
| The phone | `core/phone.rs`, `platform/phone.rs`, `views/phone.rs` |
| Running like a drop | `pour`, `drip`, `wobble` and `swell` in `motion`; `Glass::pour`; `drop_in` in `shell/surface.rs` |
| Tray icons that nobody sent again | `core/tray_kept.rs`, `platform/tray_missed.rs`; `keep`, `from_last_run` and `take_in` in `platform/tray.rs`; `probe missed` prints what Explorer has |
| Whose cover it is | `core/covers.rs` |
| Lens, Arke and Explorer | `core/folders.rs`, `platform/folders.rs` |
| Getting Lens, and the colour of both | `core/arke.rs`, `platform/arke.rs` |
| The glass behind Arke | `shell/pane.rs`, `platform/behind.rs` (`below`), `Panel::room` in `compose/liquid.rs` |
| Who finds files for Start | `core/finding.rs`, `platform/files.rs`, `platform/ask.rs` |
| Graphics card | `platform/gpu.rs` |
| Do not disturb | `platform/quiet.rs` |
| Zones | `Zone` in `core/config.rs`, `shell/layout.rs` |
| Pills of each screen | `Islands`, `Bar::islands` and `arrange_islands` in `core/config.rs`; `display_key` in `shell/state.rs`; `util::connection`; `islands` in `views/settings.rs` |
| Volume next to the music | `volume` in `views/bar.rs`; `loud` and `speaks` in `shell/state.rs`; `Side::Sound` and `Side::Both` in `overlay.rs`; `aside` in `app.rs` |
| When the bar of each screen hides | `Bar::hides`, `hide_on` and `hide_there` in `core/config.rs`; `hide_on` and `hide_change` in `shell/state.rs`; `hiding` in `views/settings.rs` |
| Tray icons of each screen | `Tray`, `Bar::tray` and `arrange_tray` in `core/config.rs`; `tray_on`, `tray_change` and `tray_drag_on` in `shell/state.rs` |
| What a panel was opened for | `Front` in `shell/state.rs`, `shape` and `sky` in `views/home.rs`, `views/weather.rs`, `Page::rearrange` in `surface.rs` |
| The month and the forecast sliding | `Folding` and `Moving` in `shell/surface.rs` |
| Glass | `compose/glass.rs`, `compose/effect.rs`, `Palette` in `shapes/color.rs` |
| Liquid glass and the drop | `compose/liquid.rs`, `compose/liquid.hlsl`; `flood`, `pane`, `drip` and `drop_over` in `shell/overlay.rs`; how it looks: `PILL`, `PANE`, `DROP`, `TINT` in `liquid.rs` |
| How good the glass is, and when it is drawn | `compose/pace.rs`; `Look::quality` and `Look::effects` in `core/config.rs` |
| The clear edge of the glass | `clear_edge` in `compose/glass.rs`, `compose/behind.rs`, `platform/behind.rs`, `look_behind` in `shell/overlay.rs` |

Good to know before changing any of it:

- A spring that is told its target again starts over from a standstill. Under a moving pointer that happens hundreds of times a second, and things hang half way:
  tell it only what is new. A test that moves the pointer once does not show this.
- A picture that arrives repaints only the strip of a list that waits for it (`Body::pictures`). Painting the whole panel for each took 14 ms, and scrolling
  through all apps stuttered. Pictures a little way out of sight are loaded ahead.
- A panel and its pill are one surface. If `views::flows` says so, the page is painted in place, as with a folder of the bar.
- An island holds on to its side of the screen (`set_anchor`), so what is at that end does not move when the width changes.
- The saturation effect takes at most 2. More is refused, and the light along the edge is then left out without a word.

## Building

With the `x86_64-pc-windows-gnullvm` toolchain, `.cargo/config.toml` links the runtime in. Without that the program needs `libunwind.dll` and ends
silently where it is missing. The linker comes from llvm-mingw, whose `bin` has to be on the `PATH`.

A running program cannot be overwritten, so release builds take turns:

```
cargo build --release                              target\release\smooth.exe
cargo build --release --target-dir target/next     target\next\release\smooth.exe
```

Before a change is done:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --target-dir target/lint -- -Dwarnings
cargo test --workspace
```

Every text goes through `tr("…")` and has a line in `crates/core/src/lang/pl.txt`. Texts that only this version has are listed in `lang/own.txt` as well: the
other 14 languages of the original do not have them and show English there. A test checks both.

## Looking at it

`smooth --render <view> out.png` paints a view without a window. Added here: `bar-apart`, `bar-long`, `home-day`, `home-timer`, `notes-many`, `media`,
`start-folders`, `start-folder`, `hub`, `hub-day`, `hub-search`, `hub-phone`, `bar-folders`, `bar-onto`, `folder-open`, `menu-app-folder`, `tray-apart`, `tray-drag`, `tray-icons`, `tray-quick`, `menu-folders`.

That shows no movement and no real glass. For those, [capture.rs](capture.rs) records what the compositor makes of a surface, frame by frame and
without anything on screen. It is not part of the program; the top of the file says how to put it in for a while.

Two traps with glass there: `CreateHostBackdropBrush` has nothing behind it, and `CreateBackdropBrush` also sees what the glass itself has already
painted, so the edge looks darker than on a real screen. Give both layers a brush of the background picture instead.

### Is it smooth?

[pace.rs](pace.rs) lets the bar slide in and out and a panel open and close over moving windows, outside of every monitor, and counts late frames. Its
top says how to put it in for a while. [cost.ps1](cost.ps1) runs such a build and says how long the graphics card worked for each frame. That tells two
versions apart even if neither is late, without putting any load on the card. What was learned from it:

- The windows behind have to be as large as real ones, and move. With small ones everything looks fine.
- Time all movements. The panels were smooth long before the bar was.
- Compare in turns, with plain glass as well (`SMOOTH_PLAIN=1`): other programs disturb both.
- Delete the old program before building. A build that failed otherwise tests the version before.

## The original

The remote `upstream` is the original. It is looked at regularly for what is worth taking over, and for nothing else. That comes over by merging `upstream/main`. Clashes are most likely in the bar, Start,
quick settings and the updater.

0.7.1 came over in stages on 29 December 2026. Left out of it, because ours has something of its own there or it does not go with it:

- the bar at the left or the right edge of the screen; our Start pill, the music and the liquid glass only know a lying one;
- what the pill shows at rest, as Start, the date and the bell are always in it;
- folders and dragging in its Start, the list of all apps with letters, where Start opens and how large it is;
- its panel for the tray icons, its search with Everything (we have that already), and the choice of a program for folders, which is with Lens and Explorer;
- islands that are only switched off for a screen, as each screen can have an arrangement of its own here;
- the slider for the tint of the glass.
- **The taskbar of Windows stays shown, only see-through** (e1ae5e1, for programs that change the keyboard layout): it came along at first and is out again. It
  slid in at the edge, and its icons were in our glass. Here it is hidden, as before.

## Open

What is not finished, what comes next and how a change is made is in [STATUS.md](STATUS.md). Besides that:

- The card of Phone Link is not documented. If its form changes, the phone is left out.

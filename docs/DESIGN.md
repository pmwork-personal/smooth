# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

Dark glass is black glass: it darkens whatever is behind it, so that white text can be read there, and adds nothing of its own. Along
its edge the colour behind shows with less taken from it, as light gathers in thick glass, but never whiter than it is. The line around it is lit from the top left. Pills, panels and tips cast no shadow; only menus do, which lie over other things.

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

### The clear edge

Towards its edge, the glass of the bar and of panels turns clear, and at the rim it bends what is behind it. The compositor cannot do that to its
backdrop brush: it refuses to move or stretch it, and has no effect that bends. So the edge is made of live pictures of the windows behind, the kind the
previews are made of (`compose/thumbs.rs`). The window manager draws them; nothing is recorded, and nothing stands still.

- `platform/behind.rs` says which windows are under the glass, lowest first, and follows them as they move. It sleeps while no bar is in sight.
- `compose/behind.rs` puts their live pictures where the windows are. Two parts of that scene are kept as pictures: one for the bar, one for the open panel. A
  single one would be as wide as the bar and as high as the panel, and is drawn again for every use. Both are a little blurred, so the glass is nowhere quite
  clear; for the panel there is one with more blur as well.
- `Glass::clear_edge` lays them under the frost, stretched about the middle of the glass, so the rim shows what is further in, and a shade over them. The frost on
  top has a mask that starts at nothing at the edge and is whole only a good way in. All numbers are constants at the top of `compose/glass.rs`. Panels have a mask
  of their own: the one for pills leaves the frost with square corners there.

Rules that were learned the hard way:

- The live pictures take a compositor that also speaks the older interface (`Gfx::older`). It is not in the documentation, nor is the function that makes
  them. If anything is missing or fails, the glass is as it was before, with light along the edge. **That happens silently**, so a test has to say whether
  the edge was really made before its picture or its timing means anything.
- A live picture stays empty unless it is in the tree of its window. There it is clipped away (`Behind::hidden`). It cannot be moved, only what holds it, and it
  takes a new size only together with the flag it was made with.
- **HDR video.** A `CompositionVisualSurface` only keeps what is brighter than white if Windows finds something as bright in it, and it does not look into
  effects. The blurred picture is a surface with nothing but an effect in it, so a video came out multiplied and cut off at white, as in screenshots. One pixel
  of the sharp picture lies under the blurred one, and all of it is right (`View::new`). To test it, a window outside of every monitor with a 16-bit float swap
  chain and fields of known brightness is enough: record the result with a 16-bit float frame pool and compare the numbers.
- It costs per use, not per pixel. Several sheets, each cut to its shape and stretched less than the one below, bend more finely, but took more than twice
  the time of the whole glass, and frames were late when the bar slid in: everything on it changes its size then.
- **Never stretch a blurred picture for each piece of glass.** Windows then blurs it again for each of them, whatever its size; that alone took half as long as all of
  the glass. Stretching a sharp one costs next to nothing. So the picture of the bar is bent first, upright only and for all pills at once, and blurred after that.
  On the one open panel both blurs are stretched, which does not matter.
- It should cost hardly more than plain glass, which takes the graphics card about half a millisecond for each frame. The card may be busy with a video.

### Liquid glass

All glass with the live backdrop is drawn by us, in both themes (`compose/liquid.rs`, `liquid.hlsl`): pills, panels, cards, menus, tips, folder cards in Start and the
settings. The glass described above is what they fall back to, and nothing else has it any more. The optics come from
[rust-glass](https://github.com/MasterKPG/rust-glass) (MIT or Apache-2.0, see `liquid.NOTICE`), written anew for DirectX 11 and cut down to what is used. The
library itself draws whole windows with an engine of its own.

- **Sources.** Two live pictures the compositor makes of its own scenes: the windows behind (`Behind::scene`), and what is on the pills (`Glass::things`).
  `GraphicsCaptureItem::CreateFromVisual` turns them into textures. It never looks at the screen, and nothing is kept.
- **A thread of its own** draws, because the drop must not wait for the rest of the program. It sleeps while nothing changes and while the bar is hidden, and
  is told through `Wish`. If it fails, `Overlay::flood` tries again, three times at most, and then the glass is the compositor's again.
- **Sheets.** The pills are on one sheet, and each shows its own part of it. Neighbours are on different strips of that sheet (`LANES`), or a pill that leaves
  shows through the one that takes its place. The drop is on a sheet above all of them. Every open panel gets one for as long as it is open.
- **What lies on our own glass** (menus, tips, folder cards, the settings) has to show that as well, and the picture of the windows behind does not have it. So these
  get a second live picture, of the bar and the panels below them (`Panel::below`, `gather`), which the shader puts on the first (`scene_on`). It is a picture of its
  own because it is as it is stored, while the other is in floats. Tips glide along the bar, so theirs is one sheet as wide as the screen.
- **The card of a carried window** is on the pointer. Its sheet is only a little larger than the card and goes along with it (`Panel::rides`, `along`), and so does the part
  of the live pictures it looks at.
- **What follows the pointer is never told to a spring.** Every movement would start that anew, and it sets out only once the pointer rests: the place where the window
  lands was 0.85 s behind. `Mark` and `Shine`, the light in the Start pill, are put there at once, and only the size of `Mark` opens on a spring. Test with a pointer that never stops.
- **No faint colour over a large area.** It has only a few steps from nothing to there, and each is a stripe, above all in HDR. Pictures taken off screen do not show it. Light
  belongs along an edge, where a step is a pixel or two; `slab` sees to that for whatever is taller than a tile.
- **The light theme** is the same glass with white in it instead of black (`Material::white`, `WHITE`), and a fine shade along the edge where the dark one has light.
- **The drop** goes to what would light up under the pointer: `Page::over`, then `drop_over` for its shape. In a wide one there is text, so that is hardly
  bent. A pill it goes around swells to its size (`Glass::swell`) and goes on bending, and the drop bends that again. The coloured light of the Start pill
  goes to the edge of the drop then (`Glass::lit`), as it could not be seen under it.
  When that pill opens into a panel, the drop fades at once (`Liquid::drop_off`), and comes back only when the panel is nearly as low as a pill again.
- **Panels, cards and the folder card in Start** have a drop of their own (`Upper`, `Panel::drops`), on a sheet above what is on them. It looks at a second live picture,
  that of their contents. `Page::aimed` says what it is over: the place that would light up, in a list only as far as that can be seen. Menus and the settings light up as before.
  On small buttons its rim is thinner and bends less (`Drop::roomy`), or that would be all there is of the icon.
- **What lies on the glass** (tiles, fields, sliders, switches) is painted by `slab` in `shell/ui.rs`: an edge with light on it, and hardly any body.
- **Two drops** are one shape in the shader (`both` in `liquid.hlsl`): a smooth minimum of their distances. How they pull at each other and give way is a function
  of nothing but how far apart they are (`pull` in `liquid.rs`), so it is the same on the way there and back. The round one counts from the end of its pill, and goes
  along with that. While pills are on their way over the edge or back, it is gone.
- **Pills that are away** keep their place on the bar in all of this, and one that comes out alone goes to the middle, right onto it. So the drop never sees them, and their
  glass is no longer drawn once they are over the edge (`Overlay::flow`, `sinks`). While some are on their way, the drop lets go.
- **From pill to panel** one glass passes into the other between two heights (`PANEL`). Only the compositor decides how much of each is seen. The thread's clock
  may be ahead, so it goes on drawing the pill far above that (`FAR`); otherwise there can be a frame with no glass at all.
- **Brightness.** The picture of the windows is in floats, as a video may be brighter than white. They are divided by what white is on that monitor
  (`util::white`).
- **Timing.** The glass is drawn once for each refresh of the screen: the thread waits for the compositor's clock. Springs are sent off at once (`Gfx::send`), and the
  glass counts them from the frame in which the compositor really began (`pace::Beat`, `Glass::sent`). So it stays with its edge even if the program is late.
  It is one frame behind the windows it shows.
- **Only what changed.** The blurred copies are made once for each picture (`Ready`), a pill is drawn again only if something under or on it is new, and a drop at rest
  not at all. The blur of the compositor is hidden while ours covers it (`Glass::cover`).
- **How good it is** (`compose/pace.rs`). `Meter` asks the card how long it worked on each picture, and `Governor` goes a step down if that is too much of a refresh, and
  up again if there is room: the full glass, a simpler one (`glass_light`, the blur over pictures half as large), and only the blur of Windows. Chips that share the memory
  of the computer begin with the simple one. A card of its own never goes below that: it runs slowly at rest, so the first pictures say little. What was found is in
  `glass.json`. The settings can fix it (*Quality*), or leave all of it out (*Glass effects*).

What costs little: 0.3 to 0.5 ms of graphics per frame on an RTX 5090, only while something changes, and some 50 MB for each screen, 25 to 40 more with a panel open.

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

The month in Home opens over the list, and the panel keeps its height. The page is painted as it will be, and for as long as it takes, pieces of that
picture and of the one before stand in for it (`Folding` in `shell/surface.rs`). All of them follow one number, so the heading, the days and the edge of
the list cannot drift apart, and a click halfway turns it around where it is.

Quick settings do the same when something else in them is shown whole: a view names the parts that move (`Block`), and `Moving` takes them from one
arrangement to the next.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

A panel opens on two springs, a quick one for its width and a slower one for its height, while the corners get a push that makes them rounder than they end up
(`Glass::pour`). What stands next to it moves on the spring of the width, or the two would run into each other. A menu begins as a small drop at its anchor, which
is the point that was clicked, so its content stays where it will be and is only uncovered.

Pictures lie above the glass and are not cut off by it. One that is new and beyond the old edge therefore waits until the glass has got there. A picture that
`holds` others is where they come out of and go into.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out when Win goes down in a game, and outside of one once Windows
has refused a key, until it takes one again. Not at every press: other programs see that key too, and Telegram lost the next letter over it. If it
fails, Windows never hears that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only
Win on its own and Alt+Tab are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the bar speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back. The windows are made see-through as well, because Explorer shows them again now and then, and
   they would flash before they are hidden again. A property on each window says so and what it was like before.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again. It is told to hide itself only if it does not already:
   being told makes Explorer arrange its taskbars anew, and it may show one of them again over that.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The pill begins with the button for Start, the time, the weather and the number of notifications, always. What it has to say comes after that, and with nothing to say it ends there.
- What is playing is in the status island, between the tray icons and the network and sound. The panel of the pill shows whole what was clicked, the forecast,
  the month or the list, and the rest in short (`Front`). It keeps its height: what opens takes the room from the list. Music that is paused leaves the bar after 20 seconds.
- The islands are in three rows: from the left end of the bar, in the middle of the screen, and up to the right end (`Zone`). One that is dragged goes
  to the nearest, and an outline shows its place there. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

A program may show a window of its own when its icon is pointed at (`NIN_POPUPOPEN`). It is told at once, as some wait a second before they do, and our
label only comes if no window has. Such programs look at where the window of the taskbar is to put theirs beside it, so ours lies where the bar is,
invisible (`tray::stand`).

When Smooth starts, it asks all programs to send their icons again (`TaskbarCreated`), as Explorer does. Some never answer: they only sent it once, only hear
messages, or run as administrator and are not reached. Two things bring theirs back:

1. **The last run.** The icons are written to `tray.json` when one comes, goes or changes how it wants to be called, and when Smooth ends. The next run begins with
   those whose window still belongs to the same program, started at the same time. Whoever does answer sends a newer picture for the same icon.
2. **Explorer.** After signing in, a program may have been there first, and its icon went to Explorer alone. Windows writes down every program that ever had one
   (`NotifyIconSettings`), and tells of a window whether it has one now (`Shell_NotifyIconGetRect`). `tray_missed::search` asks for each window of those that run,
   4, 8, 16, 32 and 90 seconds after the start. Whoever is missing is first asked by itself. By the next time the icon is taken in as it is: how the program wants to be
   told of a click is known from an earlier run, as `tray.json` also keeps those that are not there now. If it was never seen, a click opens the program.
   One is known by heart (`tray_kept::by_heart`): that of the NVIDIA settings, which belongs to a service and hears nothing of us.

Those that are not on the bar wait in a card above the arrow (`Quick::Icons`). It always floats, whatever the settings say about panels. An icon is dragged from
one to the other, or within either, and is shown where it would go (`State::tray_drag`). The card and the bar are two surfaces, so the icon changes from one to
the other halfway between them: it is taken off the old one and put on the new one in the same refresh, at the pointer, without fading (`Overlay::hold_tray`).
The card has room for it from the start, so nothing moves when it is let go of. What the rows are, and what is remembered, is worked out in `core/tray.rs`.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`. Everything is read from there: it is opened read-only, with the SQLite that comes with Windows, and only when its size or time, or that
of its write-ahead log, has changed (`core/looks.rs`). Windows tells when something is written to that folder, so in between there is only one look a minute, for
those that run out. Asking Windows for the list has it write all of it anew, 280 MB each time with 30 notifications,
which a program that looks for changes takes for one. So that is only done when reading stops working, once a minute at most, and not again until something other than the
question itself has changed the file. Then the icon of the app is shown instead of the picture.

"Do not disturb" is a switch of our own, so Windows can keep its banners back while ours are shown: notifications get into its list either way, and that is where we read
them. With `alerts.with_windows` there is only one, that of Windows. It is read officially with every look for notifications; to change it, `platform/quiet.rs`
uses the undocumented object behind the switch in the settings of Windows.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Folders in Start

`core/start.rs` keeps them: a folder is an entry among the pins, `folder:1`, and a list of apps next to them. The pins come from Windows once, by
`Export-StartLayout`, and again when the settings ask for it. That command leaves out folders and lists their apps in a row, and the file they are in (`start2.bin`) is encrypted. The tiles in
Start do say what a folder is called and how much is in it, to a screen reader. So `platform/start.rs` opens Start for a second and reads them, and
`start::sort` counts off the apps of each folder. If the two do not fit together there are no folders, rather than wrong ones.
This happens once, at the first start, and the pins do not wait for it. How it went is in `start.txt`, next to the settings.
A bar that hides stays in sight for a few seconds after the start, so that it can be seen to have started.

This copy never installs a version of the original over itself (`release::FORK`); it opens the page of the release instead.

## Folders

Arke is a separate program, and Smooth uses only what it offers to everybody: a message to its window, or `arke.exe --api` if it has none.
`core/folders.rs` knows what to say, `platform/folders.rs` says it. Two seconds without an answer, eight if Arke has to start, and Explorer shows
the folder instead. A folder opens in a tab of its own, so that no other one goes away for it.

Arke can make itself the program Windows opens folders with, in the settings of the account. Two things follow:

- A plain start of Explorer may lead to Arke. *Open Windows Explorer* therefore goes by the settings of the computer, where Arke is not. It opens at
  This PC, because Arke leaves such windows alone, while it may take one that opens at a folder.
- If Arke is deleted, folders open nowhere. So every start, and every folder that Arke did not open, looks for this (`mend`), and takes out what
  Arke wrote, and only that. An update of Arke takes its file away for a moment, hence the second look.

Choosing Explorer in the settings gives all of Windows back to it. Arke does that itself (`--quit`, then `--restore-explorer`), as it knows
what was there before; only if that fails does Smooth clean up.

## Finding files

Smooth keeps no index. Everything, Arke or Windows is asked, whichever is chosen under *Start and search*; if the chosen one is not there or takes longer
than a second and a half, Windows is. Everything answers with a message to a window of ours, some time after the question. Arke searches only by its
command line, and only with *Search this PC* switched on there. Both know whole disks, so `core/finding.rs` leaves out what Windows and programs keep for
themselves, and puts names that begin with what was typed first.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks for a new version 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `smooth.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `smooth.new.exe`, and has to answer `--version` with `Smooth x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `smooth.old.exe`, the new one to `smooth.exe`.
3. `smooth.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `smooth.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Smooth asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Smooth never sees a token.

## Files

In `%LOCALAPPDATA%\Smooth` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `tray.json` | the icons of the tray with their labels, for the next start |
| `glass.json` | the name of the graphics card, and how good the glass is that it can draw |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `smooth --try` starts beside the taskbar and takes no keys.
- `smooth --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.

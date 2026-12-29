<p align="center"><img src="docs/images/bar.jpg" width="100%" alt="The bar: the Start pill with time, weather and bell, and the apps. A round drop of glass rests on the app in use, a square one is on the app under the pointer"></p>
<h1 align="center">Smooth Glass</h1>
<p align="center">A shell for Windows 11 made of clear, bending glass: a floating bar, one large panel, and drops that flow together.</p>
<p align="center"><a href="https://github.com/pmwork-personal/smooth-glass/releases/latest">Download</a> · <a href="CHANGELOG.md">What is new</a> · <a href="https://github.com/pmwork-personal/smooth-lens">Lens, its file manager</a> · <a href="docs/FORK.md">How it differs from the program it is based on</a></p>

![The panel: search, pins and all apps on the left; time, forecast, notifications and calendar on the right](docs/images/panel.jpg)

Smooth Glass takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program written in Rust. No browser engine, no
background service, no account.

> **Early, and made for one person's taste.** So far it has run on one PC. It is careful with your taskbar, but expect rough edges.
> `smooth.exe --try` starts it next to the normal taskbar and changes nothing.

## What it does

**Glass.** The bar and its panels bend what is behind them, live, videos and HDR included. Nothing of the screen is recorded. A drop of clear glass is on
whatever you point at, and a round one rests on the app in use. When the two meet they flow together, and part again with a neck between them.

**The bar** has pills for the apps, for Start with the time, the weather and the bell, for music, sound and network, and for processor, graphics card, disks and
more. Drag them to the left, the middle or the right. Every screen can have its own pills in its own order, its own tray icons, and can hide its bar or keep it.
Apps can be put into folders, and what runs steps out of its folder for as long as it does.

**The panel** opens from the Start pill: search, pins, folders and all apps, next to the time, the forecast, notifications and the calendar. What you
clicked is shown whole and the rest in short. With *Phone Link* set up, your phone is in it too.

**Do not disturb** can be Smooth's own: Windows stays quiet, and Smooth still tells you, or the two go together. One switch decides.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Files and folders** open in [Lens](https://github.com/pmwork-personal/smooth-lens), the file manager that goes with Smooth Glass: tabs, two panes, a search over the whole computer,
and windows of the same black glass, in the same accent colour. One click brings it, on the welcome screen or under *Settings → General → Folders*. It is a program and a
project of its own, and Smooth works as well without it: then Explorer does it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete to close.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold the player, Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power mode, colour picker and
night light. The volume shows next to the music when it changes, and the wheel changes it there.

![Quick settings, dark and light](docs/images/quick.jpg)

There is a dark and a light theme, keyboard control everywhere, names and values for screen readers, and no movement when Windows is told to show no animations.

![The same panel in the light theme](docs/images/light.jpg)

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. What is new in this version is in English and Polish so far.

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen.

Turn on *Settings → Bar → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

To keep a notification-area icon on the bar, open the icons with the arrow and drag it down onto the bar.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/pmwork-personal/smooth-glass/releases/latest). It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

**Windows will warn you.** The file is not signed, so SmartScreen shows a blue window at the first start, and a virus scanner may be suspicious of a program
that hardly anybody has yet. It is built by GitHub from the code on this page, not on somebody's computer. You can check that: compare it with `SHA256SUMS.txt`
of the release, or run `gh attestation verify smooth.exe -R pmwork-personal/smooth-glass`. If you are not sure, do not run it.

To build it yourself, get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, and run `cargo build --release`; the program is then in
`target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand. They are only deleted if you say so. The program this one is based on uses the same folder, so do not
run the two on one PC.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

**Something wrong?** Tell about it under [Issues](https://github.com/pmwork-personal/smooth-glass/issues). [What helps](CONTRIBUTING.md#reporting-a-problem): your build of Windows, your
screens and their scaling, and what you did just before. Look at a screenshot before you post it: everybody can see it.

**Updates** come from inside. When there is a new version on this page, the pill says so; a click shows what is new, and *Update now* brings it. If the new version
does not start, the old one takes its place again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## What it costs

Live glass is not free. Measured on one PC with a fast graphics card and two large screens (5120 × 2160 and 1440 × 2560), December 2026:

| | |
|---|---|
| Program file | 5.5 MB, nothing beside it |
| Private memory | about 300 MB |
| Processor, in ordinary use | about 8 % of one core |

The glass is only drawn again when something behind it or on it changes. Smaller screens need less. If a graphics card cannot keep
up, the glass becomes simpler by itself, and *Settings → Appearance* has a switch to leave the effects out. How well that does on a laptop has not been tried yet.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/pmwork-personal/smooth-glass/releases) |
| Getting Lens | nothing about you or your computer, to [GitHub](https://github.com/pmwork-personal/smooth-lens/releases), when you click *Install* |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.

## Where it comes from, and the licence

Smooth Glass is based on [Smooth by fursonek](https://github.com/fursonek/smooth) and has been changed a great deal since December 2026; [docs/FORK.md](docs/FORK.md) says
how. The optics of the glass are those of [rust-glass](https://github.com/MasterKPG/rust-glass).

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under MIT or Apache 2.0. Weather data by
[Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth Glass is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.

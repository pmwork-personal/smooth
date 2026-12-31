# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 2026.12.6

A fix for clicks on the bar, for everybody.

### Fixed

- One click on an app should now be enough to bring its window on top. Windows can give it the keyboard and leave it behind the window from before; the next click then put it away, and only the third one showed it.
- Apps with a hidden helper window should come to the front as well, instead of nothing happening.

## 2026.12.5

Fixes for the bar, for everybody who has 2026.12.4.

### Fixed

- The taskbar of Windows and its icons no longer show through under the bar, and it can no longer get in the way there. That came with 2026.12.4.
- After Alt+Tab, one click on an app should be enough to bring it to the front.
- If Windows takes the space of the bar away, so that maximised windows go under it, Smooth keeps asking for it instead of giving up.

Programs that change the keyboard layout while you type, such as Mahou, may not work while Smooth runs, as before 2026.12.4.

## 2026.12.4

Nearly everything that is new in Smooth 0.7 by fursonek, with our glass on all of it, and one pill for the whole bar.

### New

- One pill for the whole bar, if you like: from side to side, around everything that is on it, or along the edge of the screen. Always, or only while a window
  is maximised. Settings → Bar → One pill for the whole bar.
- Badges on the icons of apps, such as the number of unread messages, and how far a copy or a download is.
- Drop a file on an app to open it, or a program between the apps to pin it. Shift and a click opens a new window.
- An app with several windows can go to the next one, show them all, or have an icon for each, with or without its title.
- Apps you used last can stay at the end of the bar, and so can the recycle bin. Each profile of a browser has its own icon.
- The wheel over an app can go through its windows or change how loud it is. Over the bar it can switch virtual desktops, which have an island, too.
- The graphics card tells its temperature, and you choose the card, the drive and the network adapter to show. The meters can be compact or only numbers.
- The clipboard list is encrypted, finds the text in pictures, turns links into QR codes, and forgets after as many days as you say.
- Messages of one app are together. They can show on a card in a corner, on one screen or on all, and an app can be kept quiet with a right click.
- A calendar of its own, a stopwatch, times of your own for the timer, a break after the focus, and a button to join a video call.
- The weather of each day by the hour, with the chance of rain, sunrise and sunset, UV and the air. If you want, for the place you are at.
- The volume of the program that plays, next to its keys. Sticks and disks can be ejected from the quick settings, which also have new tiles.
- Win+X has our look, with everything Windows has there. The Start button can look different.
- Sessions of GitHub Copilot and OpenCode can tell when they are done, and the AI limits know balances and several accounts of Claude Code.
- Corners, border and shadows can be changed, any font that is installed can be chosen, and contrast themes of Windows are followed.
- While Windows saves energy, Smooth does too: calmer, and with the wallpaper as glass.
- Touch screens: taps, resting, dragging and scrolling, and the keyboard of Windows when you tap a field.
- More than 20 new languages, among them Arabic and Persian from right to left. A second calendar below the days.
- A page of the settings, or all of them, can start over.
- A program of its own for computers with an ARM64 processor, `smooth-arm64.exe`. We have none to try it on, so tell us how it does on yours.

### Better

- When there are more apps than fit on the bar, the open ones stay on it, and those that do not run go behind the button with the dots.
- Folders are folders there, too. Drag one app onto another to make one, drag an app onto the bar to have it there, or change the order.
- A power plan that you change somewhere else shows in the quick settings at once, and a long list of plans scrolls.
- The bar no longer moves when the processor is at 100%.

### Fixed

- "Sleep" works on computers with Modern Standby. We could not try this one ourselves, so tell us if it still does nothing.
- The power mode in the quick settings is the one Windows uses, and changing it works. It is only there for plans that have one.
- A click on a notification can no longer open a search on another computer or a troubleshooter of Windows.
- A great many smaller things that were put right in Smooth 0.7 and 0.7.1.

An older version of Smooth cannot read the encrypted clipboard list and starts with an empty one.

## 2026.12.3

Glass that adjusts itself to your graphics card, for laptops above all.

### New

- If your graphics card cannot keep up, the glass becomes simpler by itself, so that Start and the panels should no longer stutter. A small chip
  that shares its memory with the computer may go down to a plain blur, a separate graphics card keeps the glass effects. It was made for
  laptops, but we have none to try it on, so tell us how it does on yours.
- Settings → Appearance → Quality fixes the glass at *Best* or *Simple*, if you do not want to leave it to Smooth.
- Settings → Appearance → Glass effects switches off the bending and the drops. What is behind is only blurred then.

### Better

- The glass is drawn once for each refresh of your screen, and only where something changed. While Start opens, that is about half the work for
  the graphics card.
- The glass stays with the edge of a panel that opens, even if the computer is busy.
- Start and the panels have less to do while they open. New apps are looked for a moment later, and what has not changed is not painted again.
- Smooth does less in the background, and less still while the screen is off.

### Fixed

- The icon of the NVIDIA settings beside the clock should now answer to clicks, also when it was there before Smooth started.

## 2026.12.2

An important fix for your disk, all the other fixes of Smooth 0.6.1 by fursonek, and a file manager that goes with Smooth Glass.

### Fixed

- Smooth no longer keeps Windows writing to the disk while there are notifications. That could be gigabytes within minutes.
- A hidden bar stays down when you go to the X of a notification. It comes up when you touch the edge of the screen anywhere else.
- The taskbar of Windows should no longer flash on a second screen.
- The first letter after Win+Space is no longer lost in Telegram, and programs that listen for Ctrl+Win, such as Wispr Flow, hear it again.
- Ctrl+Esc opens our Start in full-screen games too, and so does Win when a program like PowerToys has swapped it with Alt.
- Icons in the background that were missing after the start of Smooth come back.
- After a menu of the bar closes you can go on typing in the window you were in.
- The frame in Alt+Tab no longer slides behind the pictures of the windows.
- The limits of Claude are right when the Claude app comes as a package of Windows. They could stay at 100%.
- Login codes you copy are kept out of the clipboard history of Windows and are not sent to your other devices. What you copy from Google
  Password Manager in Chrome or Edge is not kept in the clipboard list.
- Settings, to-dos and the clipboard list are no longer lost when another program holds their file while Smooth starts.
- The bar goes back into place after the screen was off. We could not see this one for ourselves, so tell us if it still happens.

### New

- Lens, our own file manager: tabs, two panes, a search over the whole computer, and windows of the same black glass. One click brings it, on
  the welcome screen or under Settings → General → Folders. It is only installed if its signature is right.
- Lens and Arke can take on the accent colour of Smooth. If you use Arke, it goes on opening your folders.

### Better

- Alt+Tab lists windows by when you used them. A video that stays on top is no longer always first.
- During a game the numbers for the processor, the memory and the like go on on your other screens.
- Tooltips no longer have a dark shadow.

## 2026.12.1

The first version of Smooth Glass. It has everything of Smooth 0.6.0 by fursonek, and this on top.

### New

- Glass that bends what is behind it, live, on the bar and on every panel, in the dark and in the light theme.
- A drop of clear glass is on whatever you point at, and a round one rests on the app in use. When they meet they flow together.
- One large panel for Start, notifications, weather and calendar. What you clicked is shown whole, and the rest in short.
- Pills go to the left, the middle or the right. Every screen can have its own pills and tray icons, and can hide its bar or keep it.
- Folders for apps, in Start and on the bar. An app that runs steps out of its folder.
- The weather is in the Start pill, and its forecast opens in the panel.
- The volume shows next to the music. The wheel changes it there, and nowhere else on the bar.
- Tray icons open in a card of their own. Drag them between the bar and the card.
- Do not disturb of its own: Windows stays quiet, and Smooth still tells you. Or keep the two together, under Settings → Notifications.
- Your phone in the panel, if Phone Link is set up.
- Folders can open in Arke, and files in Start can be found by Everything or Arke.

### Better

- Tray icons of programs that do not send them again are remembered, or found after signing in.
- Smooth stays when the terminal it was started from is closed.

### Known

- It has run on one PC so far, and needs more memory than the program it is based on: about 300 MB with two large screens.
- What is new here is in English and Polish only.

## 0.6.1

This version and those below are of the program this one is based on.

### Better

- The previews of windows and the pictures in Alt+Tab are sharp enough to read. Those on the bar come sooner, and minimized windows have one,
  too.
- Alt+Tab lists windows by when you used them. A video that stays on top is no longer always first.
- On a touchpad lists follow your fingers exactly, a wheel moves as many lines as you set in Windows, and long lists can be dragged by the mark
  at their edge.
- The icons of packaged apps have no square plate behind them any more, and those of Steam games keep their transparency.
- With several screens, each bar shows the wallpaper of its own screen and follows a slideshow, an app moves to the other bar with its window,
  and during a game the numbers go on on your other screens, where the bars take clicks.
- Icons in the background: all of them are there, with a name and with the preview some programs show while you point at them. Their messages
  carry the picture of their program, and a click goes to it.
- The search forgives one slip of the fingers, finds names with accents when you type them without, and knows what was typed on the English
  layout instead of the Russian one. Pages of the settings are found by many more words.
- `localhost:3000`, `192.168.1.1` and addresses of more countries open right from the search, and `wiki …` opens the Wikipedia of your
  language.
- Adding an event understands more ways to say it: "3 p.m.", "tomorrow at 5", "this Friday", "the day after tomorrow". Turkish knows many
  more days and times.
- The home panel grows with your notifications and to-dos where the screen has the room, and the list of a day scrolls.
- The song stays in the pill until the next one begins, without a jump in between.
- Small grey text is easier to read, and black icons in the background are light on dark glass.
- "Close" is the last line in the menu of an app, where Windows has it.
- Times, sums and dates are written the way your language does it.
- The town search takes a state or a country after the name.
- A calendar can be up to 32 MB. One that is larger says so instead of staying empty.
- A calendar can also be a file on this PC, such as one exported from Outlook.
- Smooth does less while nothing changes, during a game and while the screen is off.
- Smooth starts on a fresh Windows, without anything else to install. In the Xbox mode of Windows the bar stays off the screen.
- The size is a slider now, from 70 to 150 %, instead of four steps.
- The settings say so when an island finds no room on your screen.
- Islands can be dragged while the settings are open.
- A click on the Wi-Fi network in use asks before it disconnects.
- The Wi-Fi list says which network is being joined, stays complete meanwhile, and the password can be shown while you type it.
- The wheel turns the volume and the brightness up and down over their sliders in quick settings.
- A right click on a tile opens the page Windows has for it, and on the volume slider the choice of the output.
- The sound page has buttons to the pages of Windows for spatial sound and for an output of its own for each app.
- Mice, keyboards and other devices in the Bluetooth list lead to their page in Windows.
- The battery of a laptop is green while it charges, orange with the energy saver and red when it runs out. Its percentage can always be
  there, only at 20 % or less, or never.
- The symbols next to the clock say what they mean when the pointer rests on them: the name of the network, the volume, the time the battery
  lasts.
- The search in the settings says in which section a result is.
- With floating panels switched off, the panels of the islands grow out of them, too.
- Win+E and the folders in Smooth open with the file manager you use, if it has registered itself for folders.
- A right click on another app goes straight to its menu, without a click to close the first one.
- The highlight glides over the gaps between two rows instead of going out and coming back.
- The pill keeps its width while it shows the volume, so the islands beside it stay where they are.
- Dragging the brightness of an external monitor is quicker.

### Fixed

- Smooth no longer keeps Windows writing to the disk while there are notifications. That could be gigabytes within minutes.
- The taskbar of Windows should no longer flash on a second screen, and it comes back in full, whatever happened to Smooth. If it still flashes
  for you, tell us how your screens are set up.
- Pressing Win over a game or a program that runs as administrator opens our Start instead of the one of Windows, or both.
- Games that take the whole screen for themselves no longer minimize right after they start.
- The bar comes back when Win+D shows the desktop over a game. Overlays of other tools no longer make it go away.
- The bar goes back into place after the screen was off. We could not see this one for ourselves, so tell us if it still happens.
- Two apps with the same launcher no longer share a button, and a pinned app no longer gets a second one when it is opened.
- With a hidden bar at the top, the close button of a maximized window can be clicked again.
- Maximized windows no longer end up below the bar after Explorer was restarted.
- Windows that are maximized already always follow when Smooth starts or ends and when the bar moves to another edge. At times Windows left them
  as they were: with a gap at the edge, or under the bar.
- Panels and menus open where their island is going to be, not where it was a moment ago.
- After a menu of the bar closes you can go on typing in the window you were in, and a click on an app brings its window back also when it was
  minimized a moment ago.
- The first letter after Win+Space is no longer lost in Telegram, and programs that listen for Ctrl+Win hear it again. Alt+Shift+Tab goes
  backwards every time.
- The power mode in quick settings is the one Windows uses, and changing it works.
- "Sleep" works on computers with Modern Standby. We could not try this one ourselves, so tell us if it still does nothing.
- Smooth looks at the microphones far less often, so security programs should stop asking about it. The camera icon works again on newer
  versions of Windows.
- Covers that were missing, such as those of Amazon Music, are shown, and a click on a song opens its player also when that only sits in the
  tray.
- Settings, to-dos and the clipboard list are no longer lost when another program holds their file, and one damaged entry no longer costs the
  whole list.
- What is copied while another program keeps the clipboard busy is no longer missed, and Ctrl+V right after choosing something from the list no
  longer pastes it twice.
- Login codes you copy are kept out of the clipboard history of Windows. What you copy from Google Password Manager is not kept in the list.
  Codes that look like a year are found, and a phone number is not taken for one.
- Notifications you cleared stay away after the next start. Those that showed "{title}" show their words, and a click no longer opens a
  different one.
- Events that repeat are on the right days, also around the change to summer or winter time, and a very full calendar no longer makes Smooth
  slow.
- A timer of ".5h" takes half an hour and not five.
- "1h 30" and "1:30:00" work as timers too, and a button starts what you typed.
- Networks whose key has 64 hexadecimal digits can be joined, and a second attempt to join is no longer undone by the first.
- The memory of programs is counted as in Task Manager, and the network shows no false peak after it was away.
- AI limits: the limits of Claude are right when the Claude app comes as a package of Windows, the newest reading of Codex counts, and readings
  that make no sense are left out.
- The calculator takes capital letters and `ln(e)`, and gives no answer to sums that divide by zero on the way.
- The colours and the wallpaper in the pill follow at once when the wallpaper changes.
- The last two icons missing on Windows 10 are there.
- Smooth goes on looking for updates after you switched that on. It looked only once.
- The date and the clock stand on one line. At 100 % the clock could be a pixel lower.
- Wi-Fi networks with other than plain English letters in their name can be joined.
- The switches for Wi-Fi and Bluetooth no longer jump back for a moment after a click.
- Headphones count as connected only when sound can reach them.
- The glass of the bar no longer flashes when something opens above it.
- Windows' question whether a program may make changes comes to the front, instead of waiting behind other windows.
- Smooth starts with Windows again after its file was moved.
- White tray icons turn dark on light glass, so that they can be seen.
- When the picture you chose as the icon of an app is gone, the app has its own icon again, and shortcuts to programs without an icon show
  that of their window.
- The sound after changing the volume plays at the new volume, and not at all while the sound is off.
- Events in calendars that write the time with a small "z" are at the right hour.
- The bars beside the music also dance on headphones and sound cards with many channels.

## 0.6.0

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.

More than fifty people made this version. For the languages, thank you @AlexBrin, @ltwpzhg3794-cmyk, @NikolaJyun, @giorno3247, @nazunamoe,
@networkchannel, @pavelsiller, @ardakrt, @aquirozdev, @DeadforKen, @miguepaintball, @VitorAf0nso, @luh3o, @recn1, @23xjzjdfqif123175,
@Carpethuret and @Taekominami! For everything else, thank you @4i8, @9050nasser, @AakashMutum, @adityasinha-4real, @akashsaladi,
@benoitzelsmann, @BlackSoul1337, @CJKaufman, @cremedebacuri, @Danielxpj, @daviddimi, @demacrook, @DizaDesire, @dxrk666, @fransobral,
@GOLDSTEALTH, @Hasher95, @Incognito391, @Istiak-ahamed, @lemon079, @lunar-me, @mirpri, @MMETehrani, @Normolo, @p4c1f1cu5, @pyrosensei,
@RevKM, @rudycelekli, @saltlake002, @ssh-gaurav, @uqruu8, @vijaydotin, @vladimirdeynichenko, @VoolFI71, @webtools-dotcom, @X1nDi, @Xiasts,
@yrCodem, @yuvrajsarvaiya505-lgtm, @damian5602, @melkor2193 and @brnmadalena, and everyone who wrote down what went wrong!

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.

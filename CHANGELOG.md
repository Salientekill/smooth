# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.6.4

### New

- The buttons on the bar can also open a folder, a file, a program or a website. Add them under Settings → Bar → Shortcut buttons.

### Better

- With "Behind the bar" set to "Joined", the bar takes the colour of the window next to it and follows when that changes. If the colour
  would make the bar hard to read, it keeps its own.
- Pinned apps that are no longer installed disappear from the bar and from Start. They return if the app does.

## 0.6.3

### New

- Buttons on the bar that press a shortcut for you, such as Win+D or Ctrl+Shift+Esc. Press the keys you want under Settings → Bar →
  Shortcut buttons, and give each a name and a picture.
- Choose what is behind the bar while a window is maximized: a blur of the wallpaper, one plain colour, or a single bar that joins the
  window. It is "Behind the bar" under Settings → Bar.

### Better

- Icons no longer hop until a program is there. If it takes longer, a line breathes under the icon and becomes the sign that it is open.
- The bar keeps still when a program opens: only its shorter side makes room.
- Start needs about a fifth of the processor time to open, and answers a click sooner.

## 0.6.2

### Better

- Dates such as "am 10.12", "am 5 Januar" and "10.01.2027" are understood when you add an appointment.
- An appointment at midnight has a time and is announced, instead of lasting all day.
- GitHub and calendars are asked again after five minutes when there was no network, not after an hour.

### Fixed

- Quick shortcuts with Ctrl, Shift or Alt are no longer missed while Smooth is busy.
- A second right click or middle click in quick succession counts.
- Events that last all day and repeat keep their last day in every time zone, and those on certain days of the month or the year show on
  the right days.
- A calendar with a damaged reminder shows the events after it.
- A player that does not answer no longer stops the buttons of all the others, and never shows the title of the one before.
- Black and white icons of programs in the background are shown.
- A screen reader never presses another button when a list has just changed.
- The outline of a window you drag no longer stays on the screen when the theme changes meanwhile.
- The taskbar of Windows comes back if Smooth cannot draw its bar, and keeps hiding by itself if you had set it to.

## 0.6.1

The first version of this fork of [fursonek/smooth](https://github.com/fursonek/smooth). From here on Smooth looks for new versions in this
one.

### New

- The bar can show the temperature. Turn it on under Settings → Bar. A click lists everything that tells its temperature: graphics
  cards, drives and the thermal zones of Windows.
- API keys, passwords and other secrets you copy stay out of the clipboard list. There is a switch for it under Settings → Privacy.
- Memory and processor show whole apps with all their helpers, and a right click on one ends it.
- The rings of Claude and Codex have colours of their own. Choose them under Settings → AI limits.
- The pill shows the brightness of a laptop screen when it changes.
- The greeting in the pill can be turned off, and you can say what it calls you.
- The limits of T3 Code are also found when it works inside WSL.

### Better

- Start opens above its button, and the islands stay where they are.
- Dates work when you add an appointment: "Dentist Jan 5 3pm", "5. Januar", "15/01" and "dia 15". So do "3 p.m.", "this Friday" and
  "segunda às 14h".
- The calculator knows "100+10%" and "15% de 80", and writes decimals with a comma where you do.
- Search finds "Straße" by "strasse", and Turkish, Vietnamese and Russian names without their accents. It opens addresses of more
  countries, and those in your own network.
- AI limits that nobody has written down for half an hour are pale on the bar, because they can be wrong by then.
- The bar no longer waits for the disk when it saves something, nor for a big picture you copy or paste from the list.
- Smooth does less while the screen is off or locked, or when little has changed.
- The scroll bar of a list can be dragged.

### Fixed

- To-dos and settings are no longer lost for the session when another program holds their file while Smooth starts.
- If a new version does not start completely, the old one takes its place again. What is not saved yet is settled before an
  update.
- Uninstalling an app never offers another version of it, or one of the same name somewhere else.
- A picture with absurd dimensions on the clipboard no longer stops the clipboard list, or Smooth.
- A saved Wi-Fi network asks for its password again when the old one no longer works. Networks with accents in their name can be joined.
- Text that a password manager marks as private can be pasted into the fields of Smooth.
- AltGr types letters instead of acting like Ctrl.
- The keyboard goes back to your window when a menu of the bar closes.
- Enter in Start opens what you chose, also when files are found in the meantime.
- A list no longer jumps back while you scroll, and a second mouse button no longer leaves an icon stuck halfway.
- Login codes are the number that is called the code, not another one in the same message.
- "Clear" also works while a new notification is on its way.
- Large calendars are kept whole, and one that cannot be fetched keeps its last copy. Yearly events on a certain weekday show on the
  right day.
- One island that cannot be drawn no longer takes the others with it.
- The network chart shows no false peak when the connection comes back.
- The search for new versions goes on after it was switched off and on again.
- `--install` waits for the copy that is running, so that one is left in the end.

Thank you njarrar, eylyilmaz, Yash Rawalkar, Syphoenix, Stanislav and 9050nasser, whose changes are in here, and fursonek and everybody
who made Smooth!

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

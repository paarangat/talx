# Linux: what only a real desktop can confirm

The decisions are covered by tests, pasting on X11 is tested against a real X server
(`xvfb-run -a cargo test -p talx-platform -- --ignored --test-threads=1`), and pasting on Wayland
against stand-ins for `wl-copy` and `wtype`. On one of GitHub's machines (Ubuntu, X11, Openbox) Talx
heard a recorded sentence and wrote it into Mousepad. Nobody has gone through the list below yet.

Go through it on these four, because they behave differently: **GNOME** on Wayland, **KDE** on
Wayland, **Sway** or Hyprland, and any desktop on **X11** (Xfce, Cinnamon, MATE).

## What to expect where

| | X11 | Sway, Hyprland | KDE | GNOME |
| --- | --- | --- | --- | --- |
| Paste by itself | yes | with `wtype` | with `dotool` or `ydotool` | with `dotool` or `ydotool` |
| Hold a key to talk | yes | the desktop starts `talx toggle` | the same | the same |
| Name of the app in front | yes | yes | no | no |

Where Talx cannot press keys it must copy the text and say so, at once and in plain words. Silence
is a bug.

## Pasting

Copy a sentence first. Dictate two lines with an accent and an emoji. The text appears once and in
full, and Ctrl+V afterwards gives the sentence you had copied.

- [ ] Firefox and Chrome (Gmail, Google Docs), LibreOffice, Thunderbird, VS Code, Slack, Telegram.
- [ ] GNOME Terminal, Konsole, Kitty, Alacritty, Ghostty and xterm: pasted, and the last line is not
      run.
- [ ] A Flatpak and a Snap app, and on Wayland an app that still uses X11.
- [ ] A copied picture and copied files come back unharmed.
- [ ] The text is not in the clipboard history of KDE (Klipper), GPaste or CopyQ.
- [ ] Copy something else within a second after dictating: your copy wins.
- [ ] Layouts: German, French, Russian and Arabic, each as the only one and as the second one.
- [ ] X11: with the method "Type", emoji and Hindi arrive, and the keyboard layout is as before
      afterwards (`xmodmap -pke` before and after gives the same).
- [ ] Wayland without any helper installed: the text is on the clipboard and Talx names what to
      install.

## Trigger keys and shortcuts

- [ ] X11: right Ctrl, right Alt and mouse buttons 4 and 5 start and stop recording when held. AltGr
      still writes its letters.
- [ ] X11: hold the key, lock the screen, let go, sign in again: the recording has ended.
- [ ] Wayland: Settings > Shortcuts shows the command for a shortcut of the desktop. Set one up in
      GNOME, KDE and Sway with the text shown there. It starts and stops a recording.
- [ ] `talx toggle`, `talx start`, `talx stop`, `talx cancel`, `talx note` and `talx show` work from a
      terminal while Talx runs, and starting Talx twice only shows the window.

## The pill and the window

- [ ] The pill never takes the keyboard. On Sway, Hyprland and KDE it stays above full-screen apps
      with `gtk-layer-shell` installed, and without it Talx still starts.
- [ ] GNOME on Wayland decides itself where the pill goes. It is visible and can be moved away.
- [ ] Scaling of 125 % and 150 %, and two displays with different scaling: text is sharp and nothing
      is cut off.
- [ ] GNOME has no tray without an extension: Talx is reached by starting it again, and ended in
      Settings > General or with `talx quit`.
- [ ] Orca reads the pages in order and names every button.
- [ ] An NVIDIA card with the vendor's driver: the window is not blank.

## Sound

- [ ] PipeWire and PulseAudio: the list of microphones has names people know, and no "Monitor of".
- [ ] Unplug the microphone while you talk: Talx says so, and what was said before is written.
- [ ] Mute while recording: music stops and returns. `kill -9` Talx while it records: the sound
      returns at the next start.
- [ ] Bluetooth headphones: playback is back in full quality after a dictation.

## The rest

- [ ] Start at login works after signing out and in.
- [ ] Without a keyring (a bare Sway session) Talx says that it cannot keep a key, and dictation on
      this computer still works.
- [ ] The packages: `.deb` on Ubuntu 22.04 and 24.04, `.rpm` on Fedora, AppImage on Arch.

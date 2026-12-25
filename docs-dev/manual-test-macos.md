# macOS: what only a real Mac can confirm

The macOS code is checked by the compiler and by tests of its decisions
(`crates/talx-platform/src/macos/rules.rs`, `trigger.rs`, `paste.rs`). On one of GitHub's Macs
(macOS 26, Apple silicon, permissions already given) Talx heard a recorded sentence and wrote it
into TextEdit. Those Macs are virtual and work out the words on the processor, so speech recognition
on the graphics chip is untested. Nobody has gone through the list below yet. Use the newest macOS
on Apple silicon, then repeat the parts marked **13** on macOS 13 and the parts marked **intel** on
an Intel Mac.

Test the bundle (`pnpm tauri build --debug --bundles app`) from `/Applications`, not `tauri dev`:
macOS gives permissions to the app that asks, and during development that is the terminal.

## First start (**13**, **intel**)

- [ ] The microphone question names Talx and says why. After "Allow" the next step opens by itself.
- [ ] "Allow Talx to type" opens the right page in System Settings. After the switch is on, Talx
      notices within two seconds, without a restart.
- [ ] Take the permission away again while Talx runs: the next dictation ends on the clipboard and
      Talx says why. Nothing hangs, and the keyboard still works.
- [ ] Install a new build over the old one. If macOS shows the switch as on but refuses, the message
      in Talx says to turn it off and on again.
- [ ] Dictate as soon as Talx is set up, while macOS still prepares the graphics chip. The sentence
      is complete. `talx.log` says how long the preparation took; after a restart it is much shorter.
- [ ] Started from the disk image or the Downloads folder, start at login is not registered.

## Pasting (**13**)

Copy a sentence first. Dictate two lines with an accent and an emoji. The text appears once and in
full, and Command+V afterwards gives the sentence you had copied.

| App | Look out for |
| --- | --- |
| Notes, Pages, Mail, TextEdit | One Command+Z removes everything |
| Safari, Chrome, Firefox: Gmail, Google Docs, Notion | Nothing missing at the start |
| Slack, Discord, Messages, WhatsApp | The message is not sent; the new line stays |
| VS Code, Cursor, Xcode, a JetBrains editor | No list of suggestions swallows the text |
| Terminal, iTerm2, Ghostty, Warp | Pasted, and the last line is not run |
| Microsoft Word and Excel | No question about formatting |

- [ ] The dictated text is **not** in the history of a clipboard manager such as Maccy or Paste.
- [ ] A copied picture, three files from Finder and formatted text from Pages come back unharmed.
- [ ] Copy something else within a second after dictating: your copy wins.
- [ ] Switch the layout to Dvorak, French and Russian: Command+V still pastes.
- [ ] Keep Command, Option or Shift down while the text arrives: it is still pasted.
- [ ] Password fields in Safari and in System Settings: Talx says so, and the text is on the
      clipboard. The same with "Secure Keyboard Entry" on in Terminal.
- [ ] A frozen app in front (`kill -STOP` on TextEdit): Talx answers and keeps working.

## Undo and selected text

- [ ] "Scratch that" removes the last text in Notes, Safari and Slack, and does nothing after you
      switched to another window.
- [ ] Selected text is found in Safari, Chrome, VS Code, Slack, Preview and Notes, and the clipboard
      is as before.
- [ ] With nothing selected in VS Code, the current line is not taken for a selection.

## Trigger keys (**13**, **intel**)

- [ ] Right Option, right Command, right Control, Fn (Globe) and mouse buttons 3, 4 and 5 start and
      stop recording when held.
- [ ] Right Option+E still writes an accent, and nothing is recorded.
- [ ] Fn does not also open the emoji picker or start Apple's dictation. Talx explains the setting
      that decides it.
- [ ] Hold the key, lock the screen, let go, sign in again: the recording has ended. The key works.
- [ ] The key still works after sleep, after switching users, and after an hour of use.

## The pill and the window

- [ ] The pill shows above a full-screen app and on every Space, and never takes the keyboard: the
      cursor keeps blinking in the app behind it.
- [ ] The buttons of the pill work with one click while another app is in front.
- [ ] Two displays with different scaling: the pill shows on the one with the cursor. Unplug a
      display while the pill is there: it moves to the other one.
- [ ] The three window buttons do not lie over the content, at every text size and in full screen.
- [ ] Closing the window removes the Dock icon. Opening Talx again from the Dock, Launchpad or
      Spotlight brings the window back.
- [ ] The icon in the menu bar is readable in light and dark and with a tinted wallpaper.
- [ ] VoiceOver (Command+F5) reads the pages in order, names every button and says when a recording
      starts, ends and fails.
- [ ] "Reduce motion" and "Increase contrast" in System Settings change Talx at once.

## Sound (**13**, **intel**)

- [ ] AirPods: with "Use the built-in microphone with Bluetooth headphones" on, music does not turn
      into telephone quality while you dictate.
- [ ] Unplug the microphone while you talk: Talx says so, and what was said before is written.
- [ ] Mute while recording: music stops and returns. `kill -9` Talx while it records: the sound
      returns at the next start.
- [ ] Voice model on an Intel Mac: a ten-second recording is ready in under five seconds, or Talx
      recommends a smaller model.

## The rest

- [ ] Start at login works after signing out and in, and shows under Login Items as "Talx".
- [ ] Shut down the Mac during a recording. After the next start the text is in the history.
- [ ] The key of a provider is in Keychain Access under "Talx" and nowhere else.

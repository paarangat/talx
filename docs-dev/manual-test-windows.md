# Windows: what only a real PC can confirm

The Windows code is checked by the compiler and by tests of its decisions
(`crates/talx-platform/src/windows/rules.rs`, `trigger.rs`, `paste.rs`). On one of GitHub's
machines (Windows Server 2025) Talx heard a recorded sentence and wrote it into Notepad. Nobody has
gone through the list below yet. Use Windows 11, then repeat the parts marked **10** on Windows 10
(1903 or later) and the parts marked **arm** on an ARM PC.

Before you start: copy a sentence so that you can see whether it comes back, and turn on the
clipboard history (Win+V).

## Pasting (**10**, **arm**)

Dictate two lines with an accent and an emoji. The text appears once and in full, and Ctrl+V
afterwards gives the sentence you had copied.

| App | Look out for |
| --- | --- |
| Notepad, Word, Outlook (new and classic) | One Ctrl+Z removes everything |
| Chrome, Edge, Firefox: Gmail, Google Docs, Notion | Nothing missing at the start |
| Slack, Discord, Teams, WhatsApp | The message is not sent; the new line stays |
| VS Code, a JetBrains editor | No list of suggestions swallows the text |
| Windows Terminal, PowerShell in the old console, Git Bash (mintty), PuTTY | The text is pasted, not `^V` |
| Alacritty or WezTerm | Pasted with Ctrl+Shift+V |
| Remote Desktop to another PC | Pasted there; the old clipboard returns here |

- [ ] The dictated text is **not** in Win+V, nor in a clipboard manager such as Ditto.
- [ ] Before dictating, copy each of these and paste it again afterwards: a picture from Paint, a
      picture with transparency, three files in Explorer, cells in Excel with colours, formatted
      text from Word, formatted text from Chrome.
- [ ] Dictate with the setting "restore clipboard" off: the text stays on the clipboard and is in
      Win+V.
- [ ] Dictate while no text field has the focus: after about 8 seconds Talx says that the text is
      on the clipboard, and it is.
- [ ] Copy something else within a second after dictating: your copy wins.
- [ ] Keep Ctrl, Alt, Shift or Win down while the text arrives: it is still pasted, no menu opens,
      and the key works as usual afterwards.
- [ ] Set the method to typing and dictate a page into Notepad and into Slack: no letter is
      missing, emoji are whole, and Slack does not send.
- [ ] With "press Enter" on, a chat message is sent after the text has arrived, not before.

## Places where Talx must not paste

- [ ] Task Manager or a terminal opened with "Run as administrator" in front: Talx says at once
      that the window does not accept it, and the text is on the clipboard.
- [ ] Password fields in Chrome, Edge, Firefox and in a Windows sign-in window of an app: the same.
- [ ] A frozen app in front (suspend Notepad with Process Explorer): Talx answers within 14 seconds
      and keeps working.

## Undo and selected text

- [ ] "Scratch that" removes the text in Word, Chrome, Slack and in Windows Terminal (one line).
- [ ] It does nothing after you switch to another window, and nothing the second time.
- [ ] Selected text is found in Word, Chrome, VS Code, Slack, Acrobat and Notepad, and the clipboard
      is as before.
- [ ] With nothing selected in VS Code, the current line is not taken for a selection.
- [ ] In a terminal with a running program, asking for the selection does not stop the program.

## Trigger keys (**10**, **arm**)

- [ ] Right Alt, right Ctrl, right Shift, right Win, and mouse buttons 3, 4 and 5 start and stop
      recording when held. No menu and no Start menu opens.
- [ ] German or French layout: AltGr+Q and AltGr+E still write @ and €, and nothing is recorded.
- [ ] Hold the key, press Win+L, let go, sign in again: the recording has ended. The key works.
- [ ] The key still works after sleep, after a UAC question, and after an hour of use.
- [ ] Games and fast typing feel no different with Talx running.
- [ ] Known limits, to be seen once: while a window that runs as administrator is in front, trigger
      keys do nothing. Holding right Shift for 8 seconds makes Windows ask about Filter Keys.

## The rest

- [ ] App names read "Google Chrome", "Notepad", "File Explorer", "WhatsApp" and not a file name.
      Check Store apps (Calculator, WhatsApp) too.
- [ ] The list of running apps has no "Windows Input Experience" and no app that only sleeps.
- [ ] Mute while recording: music stops and returns. End Talx in Task Manager while it records:
      the sound returns at the next start. The same with headphones unplugged while muted.
- [ ] Settings > Privacy > Microphone: turn off "Let desktop apps access your microphone". Talx
      notices. Its button opens that page.
- [ ] Start at login works after signing out and in. Turned off in Task Manager, Talx says it is off
      and does not turn itself on.
- [ ] The computer name and "Windows 11" or "Windows 10" are right in Settings.

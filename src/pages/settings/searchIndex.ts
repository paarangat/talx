/** One thing you can look for: its name, where it is, and other words people use for it. */
export interface SettingsEntry {
  title: string;
  to: string;
  words: string;
}

const entry = (title: string, to: string, words: string): SettingsEntry => ({
  title,
  to: `settings/${to}`,
  words,
});

/**
 * Only rows that are always there. Those that come and go with another setting are found through
 * their neighbour.
 */
export const settingsIndex: SettingsEntry[] = [
  entry("Open Talx when I log in", "general#login", "launch start startup autostart boot"),
  entry("Look for new versions", "general#updates", "update automatic"),
  entry("Quit Talx", "general#quit", "close exit end stop"),
  entry("Show the pill", "general#pill", "overlay bar widget hide floating position"),
  entry("How Talx writes your words", "general#method", "paste type copy insert clipboard"),
  entry("End with a space", "general#space", "trailing"),
  entry("Follow spoken commands", "general#spoken", "new line scratch that press enter voice"),
  entry("Show my numbers on Home", "general#stats", "statistics streak words time saved typing speed"),

  entry("On this computer or online", "voice#place", "cloud offline local groq deepgram key speech"),
  entry("Voice models", "voice#models", "download delete whisper parakeet nemotron size"),
  entry("Languages I speak", "voice#languages", "language hindi german spanish french detect"),
  entry("Show words while I talk", "voice#live-words", "live preview streaming"),
  entry("Keep the model ready", "voice#keep-ready", "memory ram faster"),

  entry("Writing model", "writing#way", "ollama lm studio openai groq anthropic key ai grammar rephrase"),
  entry("Try the writing model", "writing#try", "test sample"),

  entry("Shortcut to talk", "shortcuts#talk", "hotkey key hold push hands-free toggle"),
  entry("Shortcut to change the selected text", "shortcuts#change-text", "hotkey edit rewrite selection"),
  entry("Shortcut to paste again", "shortcuts#paste-again", "hotkey last"),
  entry("Shortcut to talk into a new note", "shortcuts#new-note", "hotkey quick"),
  entry("Shortcut to cancel", "shortcuts#cancel", "hotkey escape stop"),

  entry("Microphone", "sound#microphone", "input device headset airpods"),
  entry("Test the microphone", "sound#test", "level hear check"),
  entry("Avoid Bluetooth microphones", "sound#bluetooth", "airpods headset headphones"),
  entry("Turn other sound off", "sound#mute-others", "music mute pause spotify"),
  entry("Stop after silence", "sound#silence", "hands-free automatic"),
  entry("Pause before Talx writes", "sound#pause", "keep listening"),
  entry("Sound when I start and stop", "sound#sounds", "volume beep chime"),

  entry("Theme", "appearance#theme", "dark light mode colour color"),
  entry("Text size", "appearance#text-size", "font larger zoom accessibility"),
  entry("Easy-read font", "appearance#font", "dyslexia hyperlegible atkinson accessibility"),
  entry("Less movement", "appearance#motion", "animation reduce accessibility"),

  entry("What leaves this computer", "privacy#leaves", "data sent network telemetry tracking"),
  entry("Private mode", "privacy#private-mode", "incognito pause history"),
  entry("Keep my dictations", "privacy#history", "retention delete days"),
  entry("Keep the recordings", "privacy#recordings", "audio retention storage space"),
  entry("Never keep anything from some apps", "privacy#private-apps", "exclude block password"),
  entry("Save a copy of everything", "privacy#export", "export backup"),
  entry("Bring in a copy", "privacy#import", "import restore"),
  entry("Keep my notes as files too", "privacy#notes-folder", "markdown obsidian folder"),
  entry("Erase everything", "privacy#erase", "delete reset wipe"),

  entry("Check for updates", "about#update", "version upgrade"),
  entry("Source code", "about#source", "github open source"),
  entry("Report a problem", "about#report", "bug issue feedback help"),
  entry("Data folder", "about#data-folder", "files storage location"),
  entry("See the welcome steps again", "about#welcome", "onboarding setup tour"),
  entry("Who made the models", "about#credits", "licence license credits nvidia openai third-party"),
];

import { useCallback, useEffect, useState, useSyncExternalStore } from "react";

const synth: SpeechSynthesis | undefined = window.speechSynthesis;

const hasVoice = () => Boolean(synth?.getVoices().length);
/** Voices load after the page does. */
const voicesChange = (changed: () => void) => {
  synth?.addEventListener?.("voiceschanged", changed);
  return () => synth?.removeEventListener?.("voiceschanged", changed);
};

/** Reads a text with the computer's own voice. `available` is false where there is none. */
export function useReadAloud() {
  const available = useSyncExternalStore(voicesChange, hasVoice);
  const [reading, setReading] = useState(false);
  useEffect(() => () => synth?.cancel(), []);
  const toggle = useCallback((text: string, language: string | null) => {
    if (!synth) return;
    if (synth.speaking) return synth.cancel();
    const voice = new SpeechSynthesisUtterance(text);
    if (language) voice.lang = language;
    voice.onstart = () => setReading(true);
    voice.onend = voice.onerror = () => setReading(false);
    synth.speak(voice);
  }, []);
  return { available, reading, toggle };
}

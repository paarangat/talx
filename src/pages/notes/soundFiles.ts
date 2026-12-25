import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState, useSyncExternalStore } from "react";
import { call, on } from "../../lib/ipc";
import { currentPath, go } from "../../lib/router";
import { toast, toastProblem } from "../../ui";
import { inApp } from "./outside";

const KINDS = "wav mp3 m4a aac flac ogg opus mp4 mov mkv webm aiff".split(" ");

const fileName = (path: string) => path.split(/[/\\]/).pop() ?? path;

export async function chooseSoundFile(): Promise<string | null> {
  if (!inApp) return "Interview.m4a"; // A browser cannot name a file on the disk.
  return open({ multiple: false, filters: [{ name: "Sound and video", extensions: KINDS }] });
}

export async function chooseMarkdownPlace(title: string): Promise<string | null> {
  const name =
    title
      .replace(/[\\/:*?"<>|\p{Cc}]+/gu, " ")
      .trim()
      .slice(0, 80) || "Note";
  if (!inApp) return `${name}.md`;
  return save({ defaultPath: `${name}.md`, filters: [{ name: "Markdown", extensions: ["md"] }] });
}

// ---- One file at a time becomes a note. Kept outside React, because it goes on while other pages are open.

export interface Reading {
  name: string;
  /** 0 to 1 */
  done: number;
}

let reading: Reading | null = null;
const watchers = new Set<() => void>();
function set(next: Reading | null) {
  reading = next;
  for (const changed of watchers) changed();
}

export const useReading = () =>
  useSyncExternalStore(
    (changed) => {
      watchers.add(changed);
      return () => watchers.delete(changed);
    },
    () => reading,
  );

export async function readSoundFile(path: string) {
  const name = fileName(path);
  if (!KINDS.includes(name.split(".").pop()?.toLowerCase() ?? ""))
    return toast("Talx can make notes from sound and video files only.", { kind: "problem" });
  if (reading) return toast(`Talx is still busy with ${reading.name}.`, { kind: "problem" });
  set({ name, done: 0 });
  const stop = on("file-progress", (done) => set({ name, done }));
  try {
    const { id } = await call("transcribe_file", { path });
    const show = () => go(`notes/${id}`);
    // Whoever is writing something is not taken away from it.
    const typing = document.activeElement?.closest("input, textarea, [contenteditable='true']");
    if (currentPath().startsWith("notes") && !typing) show();
    else toast(`${name} is now a note.`, { action: { label: "Show it", run: show } });
  } catch (error) {
    toastProblem(error);
  } finally {
    stop();
    set(null);
  }
}

/** Files dropped anywhere on the page. True while one is held over it. */
export function useSoundDrop(): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (inApp) {
      const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === "enter") setOver(payload.paths.length > 0);
        if (payload.type === "leave" || payload.type === "drop") setOver(false);
        if (payload.type === "drop" && payload.paths[0]) readSoundFile(payload.paths[0]);
      });
      return () => void stop.then((unlisten) => unlisten());
    }
    const held = (event: DragEvent) => {
      if (!event.dataTransfer?.types.includes("Files")) return;
      event.preventDefault();
      setOver(event.type === "dragover");
      const file = event.type === "drop" && event.dataTransfer.files[0];
      if (file) readSoundFile(file.name);
    };
    const kinds = ["dragover", "dragleave", "drop"] as const;
    for (const kind of kinds) addEventListener(kind, held);
    return () => {
      for (const kind of kinds) removeEventListener(kind, held);
    };
  }, []);
  return over;
}

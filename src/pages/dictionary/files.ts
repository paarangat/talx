// Asking the system for a file. In a plain browser there is no such window and nothing is
// read or written, so any path will do.

const inApp = "__TAURI_INTERNALS__" in window;

export async function askForList(): Promise<string | null> {
  if (!inApp) return "/words.csv";
  const { open } = await import("@tauri-apps/plugin-dialog");
  return open({ multiple: false, filters: [{ name: "Word lists", extensions: ["csv", "txt"] }] });
}

export async function askWhereToSave(name: string): Promise<string | null> {
  if (!inApp) return `/${name}`;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath: name, filters: [{ name: "Word lists", extensions: ["csv"] }] });
}

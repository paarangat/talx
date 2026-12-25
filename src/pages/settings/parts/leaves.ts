import type { Provider, Settings } from "../../../lib/bindings";

export interface Leaving {
  /** "Your recordings, to Groq" */
  what: string;
  why: string;
  /** Where to change it. */
  to: string;
}

const LOOPBACK = /^(localhost|.+\.localhost|127(\.\d+){3}|\[::1\])$/;

const hostOf = (address: string) => {
  try {
    return new URL(/^\w+:\/\//.test(address) ? address : `http://${address}`).hostname;
  } catch {
    return address;
  }
};

/** The other computer a writing model's address points to, or null when it is this one. */
export function otherComputer(address: string): string | null {
  const host = hostOf(address.trim());
  return !host || LOOPBACK.test(host) ? null : host;
}

/** Everything Talx sends anywhere with these settings. The Privacy page shows it word for word. */
export function whatLeaves({ speech, writing, general }: Settings, providers: Provider[]): Leaving[] {
  const nameOf = (id: string) => providers.find((one) => one.id === id)?.name ?? id;
  const leaving: Leaving[] = [];
  if (speech.place === "cloud")
    leaving.push({
      what: `Your recordings, to ${nameOf(speech.cloudProvider)}`,
      why: "To turn them into words. Words from your dictionary go along, so that names come out right.",
      to: "settings/voice",
    });
  const writer = providers.find(({ id }) => id === writing.provider);
  const receiver = writer && (writer.local ? otherComputer(writing.baseUrl) : writer.name);
  if (receiver)
    leaving.push({
      what: `Your text, to ${receiver}`,
      why: "To tidy it. That is what you dictate, what you select to change, and notes you ask it to work on.",
      to: "settings/writing",
    });
  if (general.checkForUpdates)
    leaving.push({
      what: "A check for new versions, to GitHub",
      why: "Nothing about you or what you say goes with it.",
      to: "settings/general#updates",
    });
  return leaving;
}

/** Whether anything you say or write is among it. */
export const wordsLeave = (leaving: Leaving[]) => leaving.some(({ what }) => what.startsWith("Your "));

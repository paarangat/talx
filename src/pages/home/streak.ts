import type { Stats } from "../../lib/bindings";
import { fromIsoDate, plural } from "../../lib/format";

const SMALL = ["", "One", "Two", "Three", "Four", "Five", "Six", "Seven"];
const monthOf = new Intl.DateTimeFormat(navigator.language, { month: "long" });

type Run = Pick<Stats, "streak" | "bestStreak" | "bestStreakSince">;

/** Days in a row in a sentence that never scolds: a missed day is simply not mentioned. */
export function streakLine({ streak, bestStreak, bestStreakSince }: Run): string {
  const month = bestStreakSince && monthOf.format(fromIsoDate(bestStreakSince));
  const best = `${plural(bestStreak, "day")}${month ? `, in ${month}` : ""}`;
  if (streak < 2)
    return bestStreak < 2 ? "Every day you talk leaves a mark here." : `Your longest run is ${best}.`;
  const now = `${plural(streak, "day")} in a row`;
  if (streak >= bestStreak) return `${now}, your longest so far.`;
  const missing = SMALL[bestStreak - streak];
  if (missing && month) return `${now}. ${missing} more and you match ${month}, your longest.`;
  return `${now}. Your longest run is ${best}.`;
}

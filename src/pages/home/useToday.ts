import { useEffect, useState } from "react";

const midnight = () => new Date().setHours(0, 0, 0, 0);

/** The start of today. Changes when the day does, also when the computer slept through midnight. */
export function useToday(): number {
  const [today, setToday] = useState(midnight);
  useEffect(() => {
    const look = () => setToday(midnight());
    const timer = setInterval(look, 60_000);
    addEventListener("focus", look);
    return () => {
      clearInterval(timer);
      removeEventListener("focus", look);
    };
  }, []);
  return today;
}

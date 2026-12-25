import { useEffect, useRef, useState } from "react";
import { useModels, useSettings } from "../lib/queries";
import { toastProblem } from "../ui";
import { suitable, systemLanguage } from "./languages";
import { Microphone } from "./Microphone";
import { STEPS, type StepName, savedStep, saveStep, type Way } from "./steps";
import { TryIt } from "./TryIt";
import { Typing } from "./Typing";
import { Voice } from "./Voice";

const PAGES = { microphone: Microphone, voice: Voice, typing: Typing, try: TryIt };

/** Once, before the first step: the language of the system, and a model that knows it. */
function useFirstGuess(firstTime: boolean) {
  const { settings, update } = useSettings();
  const { data: models } = useModels();
  const due = useRef(firstTime);
  useEffect(() => {
    if (!models || !due.current) return;
    due.current = false;
    if (settings.speech.languages.length) return;
    const languages = [systemLanguage()];
    const localModel = suitable(models, languages, settings.speech.localModel);
    update({ speech: { languages, localModel } }).catch(toastProblem);
  }, [models, settings, update]);
}

/** The first start: Talx learns to hear you, to write and to type. The app follows right after. */
export default function Onboarding() {
  const { update } = useSettings();
  const [step, setStep] = useState<StepName | null>(savedStep);
  useFirstGuess(step === null);

  const current = step ?? "microphone";
  const at = STEPS.indexOf(current);
  const goTo = (next: StepName) => {
    saveStep(next);
    setStep(next);
  };
  const finish = () =>
    update({ onboardingDone: true })
      .then(() => saveStep(null))
      .catch(toastProblem);

  const [before, after] = [STEPS[at - 1], STEPS[at + 1]];
  const way: Way = {
    place: `Step ${at + 1} of ${STEPS.length}`,
    back: before ? () => goTo(before) : null,
    next: after ? () => goTo(after) : finish,
    goTo,
  };
  const Page = PAGES[current];
  return <Page key={current} way={way} />;
}

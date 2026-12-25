import { type ReactNode, useState } from "react";
import { call } from "../lib/ipc";
import { asProblem } from "../lib/problems";
import { useProviders, useSettings } from "../lib/queries";
import { OutsideLink } from "../pages/settings/parts/outside";
import { Row, Select, TextField, toastProblem } from "../ui";
import styles from "./Onboarding.module.css";
import { Step } from "./Step";
import type { Way } from "./steps";

/** Step 2 for those who rather use a service: which one, and the key for it. */
export function Cloud({ way, children }: { way: Way; children: ReactNode }) {
  const { settings, update } = useSettings();
  const { data: providers } = useProviders();
  const [key, setKey] = useState("");
  const [refused, setRefused] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  const services = providers?.filter((one) => one.speech && !one.local) ?? [];
  const service = services.find(({ id }) => id === settings.speech.cloudProvider) ?? services[0];
  if (!service) return null;

  async function checkKey(provider: typeof service) {
    if (!provider) return;
    if (!key.trim()) {
      if (provider.hasKey) way.next();
      else setRefused("Paste your key here first.");
      return;
    }
    setChecking(true);
    try {
      const { ok, problem } = await call("save_key", { provider: provider.id, key: key.trim() });
      if (!ok) return setRefused(problem?.message ?? `${provider.name} did not accept this key.`);
      await update({ speech: { cloudProvider: provider.id, cloudModel: "" } });
      way.next();
    } catch (error) {
      setRefused(asProblem(error).message);
    } finally {
      setChecking(false);
    }
  }
  return (
    <Step
      way={way}
      title="Use a cloud service"
      lead={`What you say is sent to ${service.name} and comes back as words. There is nothing to download, but it needs the internet and a key of your own.`}
      action={{ label: "Continue", run: () => checkKey(service), busy: checking }}
      skip={
        service.hasKey ? undefined : "Talx cannot write without a key. You can add one later in Settings."
      }
    >
      {children}
      <Row title="Service" hint={service.blurb}>
        <Select
          label="Service"
          value={service.id}
          onChange={(cloudProvider) => {
            setRefused(null);
            update({ speech: { cloudProvider, cloudModel: "" } }).catch(toastProblem);
          }}
          options={services.map(({ id, name }) => ({ value: id, label: name }))}
        />
      </Row>
      <form
        className={styles.key}
        onSubmit={(event) => {
          event.preventDefault();
          checkKey(service);
        }}
      >
        <TextField
          label={`Your ${service.name} key`}
          type="password"
          value={key}
          onChange={(value) => {
            setKey(value);
            setRefused(null);
          }}
          error={refused}
          hint={
            service.hasKey ? (
              "Talx has a key already. Leave this empty to keep it."
            ) : (
              <>
                {service.keyUrl && (
                  <OutsideLink to={service.keyUrl}>{`Get a key from ${service.name}`}</OutsideLink>
                )}{" "}
                It is kept in the password store of your system.
              </>
            )
          }
        />
      </form>
    </Step>
  );
}

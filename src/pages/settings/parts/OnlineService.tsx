import type { ReactNode } from "react";
import type { Provider, ProviderId } from "../../../lib/bindings";
import { Section } from "../../../ui";
import styles from "../settings.module.css";
import { KeySetting } from "./KeySetting";
import { OutsideLink } from "./outside";
import { SelectSetting } from "./Setting";

/** A service's description ends with the address of its own privacy page. */
function Blurb({ text }: { text: string }) {
  const [, words, address] = /^(.*\s)([\w.-]+\.[a-z]+\/\S*)$/.exec(text) ?? [];
  if (!address) return text;
  return (
    <>
      {words}
      <OutsideLink to={`https://${address}`}>{address}</OutsideLink>
    </>
  );
}

interface OnlineServiceProps {
  providers: Provider[];
  /** The one on the page, which may not be in use yet. */
  provider: Provider;
  /** While it cannot work: what is missing. */
  note?: string;
  onPick: (id: ProviderId) => void;
  onAccepted: () => void;
  onRemoved: () => void;
  /** More rows, once there is a key. */
  children?: ReactNode;
}

/** Which online service, and your key for it. For speech and for writing alike. */
export function OnlineService(props: OnlineServiceProps) {
  const { providers, provider, note, onPick, onAccepted, onRemoved, children } = props;
  return (
    <Section level={3} title="Online service">
      {note && (
        <p role="status" className={styles.note}>
          {note}
        </p>
      )}
      <SelectSetting
        id="service"
        title="Service"
        hint={<Blurb text={provider.blurb} />}
        value={provider.id}
        options={providers.map(({ id, name, hasKey }) => ({
          value: id,
          label: name,
          hint: hasKey ? "Key saved" : undefined,
        }))}
        onChange={onPick}
      />
      <KeySetting provider={provider} onAccepted={onAccepted} onRemoved={onRemoved} />
      {provider.hasKey && children}
    </Section>
  );
}

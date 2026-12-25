import { type Editor, useEditorState } from "@tiptap/react";
import { BubbleMenu, type BubbleMenuProps } from "@tiptap/react/menus";
import { Bold, Code, ExternalLink, Heading, Italic, Link, Quote, Strikethrough } from "lucide-react";
import { Toolbar } from "radix-ui";
import { type FormEvent, type RefObject, useEffect, useState } from "react";
import { Button, IconButton } from "../../ui";
import styles from "./FormatBar.module.css";
import { openOutside } from "./outside";

const MARKS = [
  { name: "bold", label: "Bold", icon: Bold, run: "toggleBold" },
  { name: "italic", label: "Italic", icon: Italic, run: "toggleItalic" },
  { name: "strike", label: "Strike through", icon: Strikethrough, run: "toggleStrike" },
  { name: "code", label: "Code", icon: Code, run: "toggleCode" },
] as const;
const BLOCKS = [
  { name: "heading", label: "Heading", icon: Heading, run: "toggleHeading" },
  { name: "blockquote", label: "Quote", icon: Quote, run: "toggleBlockquote" },
] as const;
const ALL = [...MARKS, ...BLOCKS];

/** "talx.app" and "me@talx.app" are what people type; links need the rest. */
const complete = (address: string) =>
  /^[a-z][a-z\d+.-]*:/i.test(address)
    ? address
    : `${/^\S+@\S+$/.test(address) ? "mailto:" : "https://"}${address}`;

const shouldShow: NonNullable<BubbleMenuProps["shouldShow"]> = ({ editor, element, state, view }) => {
  const { from, to, empty } = state.selection;
  const inUse = view.hasFocus() || element.contains(document.activeElement);
  return inUse && !empty && !editor.isActive("codeBlock") && !!state.doc.textBetween(from, to).trim();
};
const options: BubbleMenuProps["options"] = { placement: "top", offset: 8, shift: { padding: 8 } };

/** Appears over selected words. Tab or Alt+F10 goes to it, Escape back to the text. */
export function FormatBar({ editor, bar }: { editor: Editor; bar: RefObject<HTMLDivElement | null> }) {
  const [address, setAddress] = useState<string | null>(null);
  const { active, link, selected } = useEditorState({
    editor,
    selector: ({ editor }) => ({
      active: ALL.map(({ name }) => editor.isActive(name)),
      link: (editor.getAttributes("link").href as string | undefined) ?? "",
      selected: `${editor.state.selection.from} ${editor.state.selection.to}`,
    }),
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: other words, so not that link any more
  useEffect(() => setAddress(null), [selected]);

  function setLink(event: FormEvent) {
    event.preventDefault();
    const chain = editor.chain().focus().extendMarkRange("link");
    const wanted = address?.trim();
    (wanted ? chain.setLink({ href: complete(wanted) }) : chain.unsetLink()).run();
    setAddress(null);
  }
  const back = () => {
    setAddress(null);
    editor.commands.focus();
  };
  const tool = ({ name, label, icon, run }: (typeof ALL)[number]) => (
    <Toolbar.Button key={name} asChild>
      <IconButton
        label={label}
        icon={icon}
        aria-pressed={active[ALL.findIndex((one) => one.name === name)]}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          const chain = editor.chain();
          (run === "toggleHeading" ? chain.toggleHeading({ level: 2 }) : chain[run]()).run();
        }}
      />
    </Toolbar.Button>
  );

  return (
    <BubbleMenu
      editor={editor}
      shouldShow={shouldShow}
      options={options}
      updateDelay={120}
      className={styles.over}
    >
      {/* biome-ignore lint/a11y/noStaticElementInteractions: Escape works from everything inside */}
      <div ref={bar} className={styles.bar} onKeyDown={(event) => event.key === "Escape" && back()}>
        {address === null ? (
          <Toolbar.Root className={styles.tools} aria-label="Format the selected words">
            {MARKS.map(tool)}
            <Toolbar.Button asChild>
              <IconButton
                label="Link"
                icon={Link}
                aria-pressed={!!link}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => setAddress(link)}
              />
            </Toolbar.Button>
            {BLOCKS.map(tool)}
          </Toolbar.Root>
        ) : (
          <form className={styles.link} onSubmit={setLink}>
            <input
              // biome-ignore lint/a11y/noAutofocus: opened by pressing Link, to type in it
              autoFocus
              aria-label="Address of the link"
              placeholder="Address"
              spellCheck={false}
              value={address}
              onChange={(event) => setAddress(event.target.value)}
            />
            <Button type="submit" kind="quiet">
              {link && !address.trim() ? "Remove" : "Link"}
            </Button>
            {link && (
              <IconButton label="Open the link" icon={ExternalLink} onClick={() => openOutside(link)} />
            )}
          </form>
        )}
      </div>
    </BubbleMenu>
  );
}

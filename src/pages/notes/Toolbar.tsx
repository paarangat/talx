import { type Editor, useEditorState } from "@tiptap/react";
import {
  AlignLeft,
  Bold,
  Copy,
  Ellipsis,
  FileDown,
  Heading,
  List,
  ListChecks,
  type LucideIcon,
  Paintbrush,
  Pin,
  PinOff,
  Trash2,
} from "lucide-react";
import { Toolbar as Bar } from "radix-ui";
import type { NoteAction } from "../../lib/bindings";
import { Button, IconButton, Menu } from "../../ui";
import styles from "./Toolbar.module.css";
import { useMedia } from "./useMedia";

const TOOLS = [
  { name: "heading", label: "Heading", icon: Heading, run: "toggleHeading" },
  { name: "bold", label: "Bold", icon: Bold, run: "toggleBold" },
  { name: "bulletList", label: "List", icon: List, run: "toggleBulletList" },
  { name: "taskList", label: "To-do list", icon: ListChecks, run: "toggleTaskList" },
] as const;

const HELP: { action: NoteAction; label: string; icon: LucideIcon }[] = [
  { action: "tidy", label: "Tidy up", icon: Paintbrush },
  { action: "summarise", label: "Summarise", icon: AlignLeft },
  { action: "findTodos", label: "Find to-dos", icon: ListChecks },
];

interface ToolbarProps {
  editor: Editor;
  pinned: boolean;
  /** The one Talx is working on. */
  busy: NoteAction | null;
  onHelp: (action: NoteAction) => void;
  onCopy: () => void;
  onExport: () => void;
  onPin: () => void;
  onDelete: () => void;
}

/** Above the note: how the text looks at the left, what Talx can do with it at the right. */
export function Toolbar({ editor, pinned, busy, onHelp, onCopy, onExport, onPin, onDelete }: ToolbarProps) {
  const active = useEditorState({
    editor,
    selector: ({ editor }) => TOOLS.map(({ name }) => editor.isActive(name)),
  });
  const room = useMedia("(min-width: 1080px)");
  const help = HELP.map(({ action, label, icon }) => ({ label, icon, onSelect: () => onHelp(action) }));
  return (
    <div className={styles.bar}>
      <Bar.Root className={styles.group} aria-label="Format">
        {TOOLS.map(({ name, label, icon, run }, i) => (
          <Bar.Button key={name} asChild>
            <IconButton
              label={label}
              icon={icon}
              aria-pressed={active[i]}
              // Keeps the selection in the text.
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                const chain = editor.chain().focus();
                (run === "toggleHeading" ? chain.toggleHeading({ level: 2 }) : chain[run]()).run();
              }}
            />
          </Bar.Button>
        ))}
      </Bar.Root>
      <div className={styles.group}>
        {room &&
          HELP.map(({ action, label }) => (
            <Button key={action} kind="quiet" busy={busy === action} onClick={() => onHelp(action)}>
              {label}
            </Button>
          ))}
        <Menu
          label="More for this note"
          trigger={<IconButton label="More" icon={Ellipsis} />}
          items={[
            ...(room ? [] : help),
            { label: "Copy as Markdown", icon: Copy, onSelect: onCopy },
            { label: "Export…", icon: FileDown, onSelect: onExport },
            pinned
              ? { label: "Unpin", icon: PinOff, onSelect: onPin }
              : { label: "Pin to the top", icon: Pin, onSelect: onPin },
            { label: "Delete note", icon: Trash2, danger: true, onSelect: onDelete },
          ]}
        />
      </div>
    </div>
  );
}

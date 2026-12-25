import Placeholder from "@tiptap/extension-placeholder";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import { Markdown } from "@tiptap/markdown";
import { Plugin } from "@tiptap/pm/state";
import { type Content, type Editor, Extension, getSchema, type JSONContent } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { LiveWords } from "./liveWords";

/** Something that only makes sense as Markdown: a heading, a list, a quote, code, bold or a link. */
const MARKDOWN = /^(#{1,6} |[-*+] |\d+[.)] |> |```)|\*\*[^*\n]+\*\*|(^|\s)`[^`\n]+`|\[[^\]\n]+\]\([^)\s]+\)/m;

/** Text copied from a chat, a README or another notes app arrives as Markdown and should look like it. */
const PasteMarkdown = Extension.create({
  name: "pasteMarkdown",
  addProseMirrorPlugins() {
    const { editor } = this;
    return [
      new Plugin({
        props: {
          handlePaste(_view, event) {
            const text = event.clipboardData?.getData("text/plain") ?? "";
            const styled = event.clipboardData?.getData("text/html");
            if (styled || editor.isActive("codeBlock") || !MARKDOWN.test(text)) return false;
            return editor.commands.insertContent(text, { contentType: "markdown" });
          },
        },
      }),
    ];
  },
});

const shared = [
  // Markdown has no underline, and a note must survive the way there and back.
  StarterKit.configure({
    underline: false,
    heading: { levels: [1, 2, 3] },
    link: { openOnClick: false, defaultProtocol: "https" },
  }),
  TaskList,
  TaskItem.configure({
    nested: true,
    a11y: { checkboxLabel: ({ textContent }) => `Done: ${textContent || "empty to-do"}` },
  }),
  Markdown,
];

export const forReading = shared;
export const forWriting = [
  ...shared,
  Placeholder.configure({ placeholder: "Press Record and talk, or type here" }),
  PasteMarkdown,
  LiveWords,
];

const schema = getSchema(shared);

/** The stored document, or the Markdown beside it when that cannot be read. Never an empty note for a full one. */
export function contentOf({ doc, markdown }: { doc: string; markdown: string }): {
  content: Content;
  contentType: "json" | "markdown";
} {
  try {
    const json = JSON.parse(doc) as JSONContent;
    schema.nodeFromJSON(json).check();
    return { content: json, contentType: "json" };
  } catch {
    return { content: markdown, contentType: "markdown" };
  }
}

/** The text without the empty lines the editor keeps at the end for the cursor. */
export function writtenIn(editor: Editor): { doc: string; markdown: string } {
  const json = editor.getJSON();
  const blocks = json.content ?? [];
  let end = blocks.length;
  while (end > 1 && blocks[end - 1]?.type === "paragraph" && !blocks[end - 1]?.content?.length) end--;
  const doc = { ...json, content: blocks.slice(0, end) };
  return { doc: JSON.stringify(doc), markdown: editor.markdown?.serialize(doc).trim() ?? "" };
}

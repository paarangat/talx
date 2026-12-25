import { closeHistory } from "@tiptap/pm/history";
import { Fragment, type Node, Slice } from "@tiptap/pm/model";
import { type EditorState, Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { type Editor, Extension } from "@tiptap/react";
import type { LiveWords as Heard } from "../../lib/bindings";
import styles from "./NoteEditor.module.css";

// Words appear in the note while somebody talks, before they are final. They are only drawn there,
// not part of the text, so typing, undo and saving do not notice them. When the recording is
// written, its words take their place.

interface Talk extends Heard {
  /** Where the words go, or null for the end of the note. Moves along with typing before it. */
  at: number | null;
}

const key = new PluginKey<Talk | null>("liveWords");

const endsWithSpace = (text: string) => !text || /\s$/.test(text);

/** The empty paragraph at the end, when there is one. */
const emptyEnd = ({ lastChild }: Node) =>
  lastChild?.type.name === "paragraph" && !lastChild.content.size ? lastChild : null;

/** The text of the block around a position, before and after it. */
function around(doc: Node, at: number) {
  const { parent, parentOffset } = doc.resolve(at);
  return {
    before: parent.textBetween(0, parentOffset, undefined, " "),
    after: parent.textBetween(parentOffset, parent.content.size, undefined, " "),
  };
}

function draw({ settled, moving }: Talk, block: boolean, space: boolean) {
  const words = document.createElement(block ? "p" : "span");
  words.className = styles.live ?? "";
  words.dir = "auto";
  // Heard out loud by whoever is talking; read out it would talk over them.
  words.ariaHidden = "true";
  const still = document.createElement("span");
  still.textContent = `${space ? " " : ""}${settled}${settled && moving ? " " : ""}`;
  const soft = document.createElement("span");
  soft.className = styles.moving ?? "";
  soft.textContent = moving;
  words.append(still, soft);
  return words;
}

function decorate(state: EditorState) {
  const talk = key.getState(state);
  if (!talk || !(talk.settled || talk.moving)) return null;
  const { doc } = state;
  const own = talk.at === null && !emptyEnd(doc);
  const at = talk.at ?? doc.content.size - (own ? 0 : 1);
  const space = !own && !endsWithSpace(around(doc, at).before);
  return DecorationSet.create(doc, [
    Decoration.widget(at, () => draw(talk, own, space), { side: 1, ignoreSelection: true }),
  ]);
}

export const LiveWords = Extension.create({
  name: "liveWords",
  addProseMirrorPlugins() {
    return [
      new Plugin<Talk | null>({
        key,
        state: {
          init: () => null,
          apply(tr, talk) {
            const next = tr.getMeta(key) as Talk | null | undefined;
            if (next !== undefined) return next;
            if (!talk || talk.at === null || !tr.docChanged) return talk;
            return { ...talk, at: tr.mapping.map(talk.at) };
          },
        },
        props: { decorations: decorate },
      }),
    ];
  },
});

const tell = ({ view }: Editor, talk: Talk | null) => view.dispatch(view.state.tr.setMeta(key, talk));

export const startWords = (editor: Editor, at: number | null) =>
  tell(editor, { at, settled: "", moving: "" });

export function showWords(editor: Editor, heard: Heard) {
  const talk = key.getState(editor.state);
  if (talk) tell(editor, { ...talk, ...heard });
}

export const endWords = (editor: Editor) => key.getState(editor.state) && tell(editor, null);

function insertAt(tr: Transaction, at: number, words: string[]) {
  const { schema } = tr.doc.type;
  const { parent } = tr.doc.resolve(at);
  if (parent.type.spec.code) return tr.insertText(words.join("\n"), at);
  const { before, after } = around(tr.doc, at);
  const last = words.length - 1;
  const paragraphs = words.map((text, i) => {
    const open = i === 0 && !endsWithSpace(before) ? " " : "";
    const close = i === last && after && !/^[\s.,;:!?)]/.test(after) ? " " : "";
    return schema.nodes.paragraph?.create(null, schema.text(open + text + close)) as Node;
  });
  // Open at both ends: the first and the last paragraph flow into the text around them.
  return tr.replace(at, at, new Slice(Fragment.from(paragraphs), 1, 1));
}

function insertAtEnd(tr: Transaction, words: string[]) {
  const { schema } = tr.doc.type;
  const paragraphs = words.map((text) => schema.nodes.paragraph?.create(null, schema.text(text)) as Node);
  const end = tr.doc.content.size;
  return tr.replaceWith(end - (emptyEnd(tr.doc)?.nodeSize ?? 0), end, paragraphs);
}

/** The words are final: into the note, where they were heard. One step for undo. */
export function placeWords(editor: Editor, text: string) {
  const { state, view } = editor;
  const words = text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const at = key.getState(state)?.at ?? null;
  const tr = closeHistory(state.tr).setMeta(key, null);
  const inText = at !== null && state.doc.resolve(at).parent.isTextblock;
  if (words.length) inText ? insertAt(tr, at, words) : insertAtEnd(tr, words);
  view.dispatch(tr);
}

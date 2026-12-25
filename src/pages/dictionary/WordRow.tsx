import { Pencil, Trash2 } from "lucide-react";
import { memo } from "react";
import type { Word } from "../../lib/ipc";
import { IconButton } from "../../ui";
import { focusNeighbour, Pair } from "./Pairs";

interface WordRowProps {
  word: Word;
  fresh: boolean;
  onEdit: (word: Word) => void;
  onDelete: (word: Word) => void;
  /** Where the focus goes when the last row is gone. */
  home: () => HTMLElement | null;
}

export const editButton = (id: string) => document.getElementById(`edit-${id}`);

export const WordRow = memo(function WordRow({ word, fresh, onEdit, onDelete, home }: WordRowProps) {
  return (
    <Pair
      fresh={fresh}
      first={
        <>
          <span dir="auto">{word.word}</span>
          {word.learned && (
            <span className="quiet small">
              learned<span className="sr"> from a correction</span>
            </span>
          )}
        </>
      }
      second={
        word.heard.length > 0 && (
          <span dir="auto">
            <span className="sr">sounds like </span>
            {word.heard.join(", ")}
          </span>
        )
      }
      uses={word.uses}
      actions={
        <>
          <IconButton
            id={`edit-${word.id}`}
            icon={Pencil}
            label={`Edit ${word.word}`}
            onClick={() => onEdit(word)}
          />
          <IconButton
            data-delete
            icon={Trash2}
            label={`Delete ${word.word}`}
            onClick={(event) => {
              focusNeighbour(event.currentTarget, home);
              onDelete(word);
            }}
          />
        </>
      }
    />
  );
});

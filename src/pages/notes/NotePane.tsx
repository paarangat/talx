import { useQuery } from "@tanstack/react-query";
import { call } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { keys } from "../../lib/queries";
import { Button } from "../../ui";
import { NoteEditor } from "./NoteEditor";
import styles from "./Notes.module.css";

interface NotePaneProps {
  id: string;
  isNew: boolean;
  onDelete: (id: string) => Promise<void>;
}

/** Fetches the note anew each time it is opened: words may have been added to it meanwhile. */
export function NotePane({ id, isNew, onDelete }: NotePaneProps) {
  const { data, error, refetch } = useQuery({
    queryKey: keys.note(id),
    queryFn: () => call("get_note", { id }),
    gcTime: 0,
  });
  if (data) return <NoteEditor note={data} isNew={isNew} onDelete={onDelete} />;
  if (!error) return <div />;
  return (
    <div role="alert" className={styles.problem}>
      <p>{asProblem(error).message}</p>
      <Button onClick={() => refetch()}>Try again</Button>
    </div>
  );
}

import {
  QueryClient as Client,
  type InfiniteData,
  type QueryClient,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { useCallback } from "react";
import type { Changed, Dictation, DictationDetail, LocalModel, SessionState, Settings } from "./bindings";
import { call, on } from "./ipc";

// Everything the interface reads, once. Data stays fresh through the app's events, not by
// asking again: `connect` turns them into cache updates.

export const keys = {
  settings: ["settings"],
  session: ["session"],
  dictations: ["dictations"],
  dictation: (id: string) => ["dictation", id],
  stats: ["stats"],
  days: ["days"],
  notes: ["notes"],
  note: (id: string) => ["note", id],
  words: ["words"],
  snippets: ["snippets"],
  styles: ["styles"],
  models: ["models"],
  providers: ["providers"],
  permissions: ["permissions"],
  microphones: ["microphones"],
  appInfo: ["appInfo"],
  runningApps: ["runningApps"],
} as const;

const STALE: Record<Changed, readonly (readonly string[])[]> = {
  history: [keys.dictations, ["dictation"], keys.stats, keys.days],
  // Only the list: an open note is newer in the editor than in the database.
  notes: [keys.notes],
  dictionary: [keys.words],
  snippets: [keys.snippets],
  styles: [keys.styles],
  models: [keys.models],
  providers: [keys.providers],
  permissions: [keys.permissions],
  microphones: [keys.microphones],
};

export const createClient = () =>
  new Client({
    defaultOptions: {
      queries: {
        staleTime: Number.POSITIVE_INFINITY,
        retry: false,
        refetchOnWindowFocus: false,
        networkMode: "always",
      },
      mutations: { networkMode: "always" },
    },
  });

/** Keeps the cache in step with the app. Each window calls it once; returns how to stop. */
export function connect(client: QueryClient) {
  const stops = [
    on("settings", (settings) => client.setQueryData(keys.settings, settings)),
    on("session", (session) => client.setQueryData(keys.session, session)),
    on("permissions", (permissions) => client.setQueryData(keys.permissions, permissions)),
    on("changed", (what) => {
      for (const queryKey of STALE[what]) client.invalidateQueries({ queryKey });
    }),
    on("model", (model) =>
      client.setQueryData<LocalModel[]>(keys.models, (all) =>
        all?.map((old) => (old.id === model.id ? model : old)),
      ),
    ),
  ];
  return () => {
    for (const stop of stops) stop();
  };
}

// ---- settings

type Partly<T> = {
  [K in keyof T]?: T[K] extends unknown[] | null ? T[K] : T[K] extends object ? Partial<T[K]> : T[K];
};

function merge(settings: Settings, patch: Partly<Settings>): Settings {
  const next: Record<string, unknown> = { ...settings };
  for (const [section, value] of Object.entries(patch))
    next[section] = typeof value === "object" ? { ...(next[section] as object), ...value } : value;
  return next as unknown as Settings;
}

/** `update({ appearance: { theme: "dark" } })` shows at once and is saved behind it. */
export function useSettings() {
  const client = useQueryClient();
  const { data: settings } = useSuspenseQuery({
    queryKey: keys.settings,
    queryFn: () => call("get_settings"),
  });
  const { mutateAsync } = useMutation({
    mutationFn: (next: Settings) => call("save_settings", { settings: next }),
    scope: { id: "settings" },
    onError: () => client.invalidateQueries({ queryKey: keys.settings }),
  });
  const update = useCallback(
    async (patch: Partly<Settings>) => {
      // Two quick changes must build on each other, not on what this render saw.
      const next = merge(client.getQueryData<Settings>(keys.settings) ?? settings, patch);
      client.setQueryData(keys.settings, next);
      return mutateAsync(next);
    },
    [client, mutateAsync, settings],
  );
  return { settings, update };
}

// ---- talking

export const IDLE: SessionState = {
  phase: "idle",
  mode: "hold",
  startedAt: null,
  live: null,
  dictationId: null,
  words: null,
  appName: null,
  noteId: null,
  problem: null,
  undoUntil: null,
};

export const useSession = () =>
  useQuery({ queryKey: keys.session, queryFn: () => call("session_state") }).data ?? IDLE;

/** Sound is being recorded now. */
export const isListening = ({ phase }: SessionState) =>
  phase === "starting" || phase === "listening" || phase === "paused";

/** The recording is over and Talx is still writing. */
export const isWriting = ({ phase }: SessionState) => phase === "hearing" || phase === "tidying";

// ---- history

/** Everything since a moment, newest first. */
export const useDictationsSince = (since: number) =>
  useQuery({
    queryKey: [...keys.dictations, "since", since],
    queryFn: () => call("list_dictations", { query: { text: "", before: null, since, limit: 500 } }),
  });

export const PAGE = 40;

/** Older ones in pages, newest first. `before` is where to start. */
export function useOlderDictations(before: number) {
  return useInfiniteQuery<Dictation[], Error, InfiniteData<Dictation[]>, readonly unknown[], number>({
    queryKey: [...keys.dictations, "before", before],
    initialPageParam: before,
    queryFn: ({ pageParam }) =>
      call("list_dictations", { query: { text: "", before: pageParam, since: null, limit: PAGE } }),
    getNextPageParam: (page) => (page.length < PAGE ? undefined : page.at(-1)?.createdAt),
  });
}

export const useFoundDictations = (text: string, limit: number) =>
  useQuery({
    queryKey: [...keys.dictations, "find", text, limit],
    queryFn: () => call("list_dictations", { query: { text, before: null, since: null, limit } }),
    placeholderData: (previous) => previous,
  });

export const useDictation = (id: string) =>
  useQuery({ queryKey: keys.dictation(id), queryFn: () => call("get_dictation", { id }) });

/** For the commands that answer with the changed dictation. */
export function useDictationChange<Args>(run: (args: Args) => Promise<DictationDetail>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: run,
    onSuccess: (detail) => {
      client.setQueryData(keys.dictation(detail.dictation.id), detail);
      client.invalidateQueries({ queryKey: keys.dictations });
    },
  });
}

export const useStats = () => useQuery({ queryKey: keys.stats, queryFn: () => call("get_stats") });

/** Local dates like "2026-12-24", both included. */
export const useDays = (from: string, to: string) =>
  useQuery({ queryKey: [...keys.days, from, to], queryFn: () => call("list_days", { from, to }) });

// ---- notes, dictionary, snippets, styles

export const useNotes = (text = "") =>
  useQuery({
    queryKey: [...keys.notes, text],
    queryFn: () => call("list_notes", { text }),
    placeholderData: (previous) => previous,
  });

export const useNote = (id: string | null) =>
  useQuery({
    queryKey: keys.note(id ?? ""),
    queryFn: () => call("get_note", { id: id ?? "" }),
    enabled: Boolean(id),
  });

export const useWords = () => useQuery({ queryKey: keys.words, queryFn: () => call("list_words") });
export const useSnippets = () => useQuery({ queryKey: keys.snippets, queryFn: () => call("list_snippets") });
export const useStyles = () => useQuery({ queryKey: keys.styles, queryFn: () => call("list_styles") });

// ---- models, system

export const useModels = () => useQuery({ queryKey: keys.models, queryFn: () => call("list_models") });
export const useProviders = () =>
  useQuery({ queryKey: keys.providers, queryFn: () => call("list_providers") });
export const usePermissions = () =>
  useQuery({ queryKey: keys.permissions, queryFn: () => call("get_permissions") });
export const useMicrophones = () =>
  useQuery({ queryKey: keys.microphones, queryFn: () => call("list_microphones") });
export const useAppInfo = () => useQuery({ queryKey: keys.appInfo, queryFn: () => call("app_info") });
/** Asked anew each time a list of apps opens. */
export const useRunningApps = () =>
  useQuery({ queryKey: keys.runningApps, queryFn: () => call("list_running_apps"), staleTime: 0 });

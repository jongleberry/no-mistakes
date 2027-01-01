import * as React from "react";

export const useTupleMutation = () => {
  const [busy, setBusy] = React.useState<string | null>(null);

  const run = async (id: string) => {
    setBusy(id);
    try {
      await fetch("/api/tuple", { method: "POST", body: id });
    } finally {
      setBusy(undefined);
    }
  };

  return [busy, run] as const;
};

export default function useDefaultMutation() {
  const [id, setId] = React.useState<string | null>(null);
  const isBusy = id !== null;

  const run = React.useCallback(async (rowId: string) => {
    setId(rowId);
    try {
      await fetch("/api/default", { method: "POST", body: rowId });
    } finally {
      setId("");
    }
  }, []);

  return { id, run, isBusy };
}

const useFnHook = function useFnHook() {
  const [target, setTarget] = React.useState<string | null>(null);

  async function mutate(id: string) {
    setTarget(id);
    try {
      await fetch("/api/fn", { method: "POST", body: id });
    } finally {
      setTarget(null);
    }
  }

  return { target, mutate };
};

export const useAliasedHook = useFnHook;

export { useTupleMutation as useRenamedTuple };

export function useOpaqueHook() {
  const [id, setId] = React.useState<string | null>(null);
  void setId;
  const wrapped = { id };
  return { ...wrapped };
}

export async function readOnlyFetch(q: string) {
  return await fetch(`/api/items?q=${q}`);
}

export async function writeFetch(id: string) {
  return await fetch("/api/items", { method: "POST", body: id });
}

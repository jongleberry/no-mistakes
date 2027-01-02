import { useState as useSlot } from "react";

interface Entry {
  code: string;
  title: string;
}

declare function dispatchChange(code: string): Promise<void>;

export function CatalogList({ entries }: { entries: Entry[] }) {
  const [token, writeToken] = useSlot<string | null>(null);

  async function trigger(target: string) {
    writeToken(target);
    try {
      await dispatchChange(target);
    } finally {
      writeToken(null);
    }
  }

  return (
    <div>
      {entries.map((entry) => (
        <button
          key={entry.code}
          type="button"
          disabled={token === entry.code}
          onClick={() => trigger(entry.code)}
        >
          {entry.title}
        </button>
      ))}
    </div>
  );
}

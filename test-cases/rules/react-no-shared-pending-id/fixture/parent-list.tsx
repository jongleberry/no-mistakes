import { useState } from "react";
import { ChildTable } from "./child-table";

interface RecordEntry {
  id: string;
  title: string;
}

declare function removeEntry(id: string): Promise<void>;

export function ParentList({ entries }: { entries: RecordEntry[] }) {
  const [busyId, setBusyId] = useState<string | null>(null);

  async function onRemove(id: string) {
    setBusyId(id);
    try {
      await removeEntry(id);
    } finally {
      setBusyId(null);
    }
  }

  return <ChildTable entries={entries} active={busyId} onRemove={onRemove} />;
}

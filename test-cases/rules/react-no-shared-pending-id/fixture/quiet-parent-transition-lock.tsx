import { useState, useTransition } from "react";
import { QuietParentTransitionTable } from "./quiet-parent-transition-table";

interface Row {
  id: string;
  label: string;
}

declare function saveRow(id: string): Promise<void>;

export function QuietParentTransitionLock({ rows }: { rows: Row[] }) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [isPending, startTransition] = useTransition();

  function onRun(id: string) {
    startTransition(async () => {
      setPendingId(id);
      try {
        await saveRow(id);
      } finally {
        setPendingId(null);
      }
    });
  }

  return (
    <QuietParentTransitionTable
      rows={rows}
      pendingId={pendingId}
      isPending={isPending}
      onRun={onRun}
    />
  );
}

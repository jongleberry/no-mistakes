import { useState } from "react";

declare function archiveItem(id: string): Promise<void>;

export function useRowMutation() {
  const [activeId, setActiveId] = useState<string | null>(null);

  async function archive(id: string) {
    setActiveId(id);
    try {
      await archiveItem(id);
    } finally {
      setActiveId(null);
    }
  }

  return { activeId, archive };
}

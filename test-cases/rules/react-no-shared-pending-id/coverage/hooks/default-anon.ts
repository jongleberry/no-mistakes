import { useState } from "react";

declare function save(id: string): Promise<void>;

export default function () {
  const [id, setId] = useState<string | null>(null);
  async function run(rowId: string) {
    setId(rowId);
    try {
      await save(rowId);
    } finally {
      setId(null);
    }
  }
  return { id, run };
}

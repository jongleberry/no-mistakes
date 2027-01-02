import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    try {
      if (ready) throw error;
      await save();
    } catch {
      recover();
    } finally {
      setBusy(false);
    }
    setActive(null);
  }
  return submit;
}

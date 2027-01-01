import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    try {
      if (ready) return;
      await save();
    } finally {
      setBusy(false);
    }
    setActive(null);
  }
  return submit;
}

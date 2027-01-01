import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    while (running) {
      try {
        if (ready) continue;
        await save();
      } finally {
        setBusy(false);
      }
      setActive(null);
    }
  }
  return submit;
}

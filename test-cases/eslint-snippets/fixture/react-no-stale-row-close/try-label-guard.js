import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    work: {
      try {
        if (ready) break work;
        await save();
      } finally {
        setBusy(false);
      }
      setActive(null);
    }
    setActive(null);
  }
  return submit;
}

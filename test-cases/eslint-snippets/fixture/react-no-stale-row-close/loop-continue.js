import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    do {
      if (ready) continue;
      await save();
    } while (again);
    setActive(null);
  }
  return submit;
}

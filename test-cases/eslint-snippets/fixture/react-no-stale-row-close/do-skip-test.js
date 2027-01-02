import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    do {
      if (ready) break;
    } while (await save());
    setActive(null);
  }
  return submit;
}

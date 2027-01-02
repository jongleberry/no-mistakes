import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    while (ready) {
      await save();
    }
    setActive(null);
  }
  return submit;
}

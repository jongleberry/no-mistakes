import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    for (const x of await load()) {
    }
    setActive(null);
  }
  return submit;
}

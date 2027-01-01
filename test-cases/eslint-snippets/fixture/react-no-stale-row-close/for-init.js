import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    for (let x = await load(); x; x--) {}
    setActive(null);
  }
  return submit;
}

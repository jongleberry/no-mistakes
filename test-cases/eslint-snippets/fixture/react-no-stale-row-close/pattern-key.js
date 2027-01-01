import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    const { [await load()]: x } = data;
    setActive(null);
  }
  return submit;
}

import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    const { x = await save() } = data;
    setActive(null);
  }
  return submit;
}

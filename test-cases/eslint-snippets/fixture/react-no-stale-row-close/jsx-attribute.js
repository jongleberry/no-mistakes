import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    const view = <Row value={await load()} />;
    setActive(null);
  }
  return submit;
}

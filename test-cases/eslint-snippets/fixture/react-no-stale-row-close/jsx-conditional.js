import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    const view = <Row>{ready && (await load())}</Row>;
    setActive(null);
  }
  return submit;
}

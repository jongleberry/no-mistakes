import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    const view = (
      <>
        <Row>{await load()}</Row>
      </>
    );
    setActive(null);
  }
  return submit;
}

import * as UI from "react";
export function Grid() {
  const [active, setActive] = UI.useState(null);
  async function submit(key) {
    await persist(key);
    setActive(null);
  }
  return submit;
}

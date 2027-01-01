import { useSave } from "external";

export function Manual() {
  const { pendingId, save } = useSave();
  return <>
    <button disabled={pendingId === "a"} onClick={() => save("a")} />
    <button disabled={pendingId === "b"} onClick={() => save("b")} />
  </>;
}

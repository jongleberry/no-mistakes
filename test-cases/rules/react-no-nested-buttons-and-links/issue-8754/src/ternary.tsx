export function Ternary({ on }: { on: boolean }) {
  return <button type="button">{on ? "Hide" : "Show"}</button>;
}

export function Harness() {
  return <button onClick={() => import("./lazy")} />;
}

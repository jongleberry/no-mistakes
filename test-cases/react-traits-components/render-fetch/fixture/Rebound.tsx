export function Rebound() {
  let load = () => {};
  load = () => fetch("/rebound");
  load();
  return <div />;
}

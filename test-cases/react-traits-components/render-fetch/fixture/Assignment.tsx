export function Assigned() {
  let load;
  load = () => fetch("/assigned");
  load();
  return <div />;
}

export function ObjectLoader() {
  const api = { load: () => fetch("/object"), later: () => fetch("/unused") };
  api.load();
  return <div />;
}

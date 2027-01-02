export function Choice({ flag }) {
  const a = () => fetch("/a");
  const b = () => fetch("/b");
  const load = flag ? a : b;
  load();
  return <div />;
}

export function Unresolved({ flag }) {
  function choose() {
    if (flag) return () => fetch("/first");
    return () => fetch("/second");
  }
  choose()();
  return <div />;
}

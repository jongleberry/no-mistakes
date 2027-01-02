export function StoredChoice({ flag }) {
  function choose() {
    if (flag) return () => fetch("/first");
    return () => fetch("/second");
  }
  const chosen = choose();
  chosen();
  return <div />;
}

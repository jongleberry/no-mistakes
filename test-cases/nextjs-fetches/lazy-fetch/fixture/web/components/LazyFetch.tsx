export function LazyFetch() {
  void fetch("/api/pastebin/lazy-component");
  return <div>lazy</div>;
}

export function Helpers() {
  function run(fn = () => fetch("/default")) { [1].map(() => fn()); }
  run();
  run(() => fetch("/captured"));
  const load = () => fetch("/outer");
  { const load = () => fetch("/shadow"); }
  const other = function load() { fetch("/named"); };
  load();
  function factory() { return () => fetch("/result"); }
  factory()();
  return <button onClick={other} />;
}

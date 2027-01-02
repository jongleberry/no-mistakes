function load() { return fetch("/returned"); }

export function Returned(flag) {
  let h = { run: load };
  if (flag) h = { run: () => null };
  function choose() { return h.run; }
  return choose()();
}

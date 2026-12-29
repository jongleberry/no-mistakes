export function declared(task) {
  function run() { if (task.name === "sync") return 1; }
  return run();
}

export function bound(task) {
  const run = function () { if (task.name === "sync") return 1; };
  return run();
}

export function unrelated(job) {
  if (job.name === "sync") return items.map((item) => item.name);
}

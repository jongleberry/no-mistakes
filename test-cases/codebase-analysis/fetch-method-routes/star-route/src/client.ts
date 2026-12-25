const METHOD = "POST";

export function loadAll(opts: RequestInit) {
  fetch("/items?page=1", opts);
  fetch("/items?page=1", { method: METHOD });
  fetch("/dual?sort=asc&bad=1");
  fetch("/dual?page=1", { method: METHOD });
  fetch("/dual?page=1", opts);
}

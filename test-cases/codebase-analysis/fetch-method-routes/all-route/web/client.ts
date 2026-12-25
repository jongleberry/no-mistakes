const VERB = "post";

export function callAllRoutes() {
  fetch("/api/items?bogus=1&keep=1", { method: VERB });
  fetch("/api/items?literalBad=1", { method: "DELETE" });
  fetch("/api/items?tplBad=1", { method: `patch` });
  fetch("/api/exact?ok=1", { method: VERB });
}

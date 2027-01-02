import { query as run } from "@example/db";

export function defaultMarker() {
  // lock-reason: prevents: lost updates; writer: competing worker
  run("UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)");
}

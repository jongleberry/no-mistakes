import { query as run } from "@example/db";

export function customMarker() {
  // because-lock: prevents: lost updates; writer: competing worker
  run("UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)");
}

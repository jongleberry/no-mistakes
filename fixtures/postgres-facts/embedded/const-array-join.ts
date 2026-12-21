import { read } from "@example/db";

const columns = ["a", "b"] as const;

export function readColumns() {
  return read(`SELECT "${columns.join('", "')}" FROM items`);
}

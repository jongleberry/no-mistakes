import { read } from "@example/db";
import { buildQuery, getSession } from "./helpers.mts";

export function list() {
  const { roles } = getSession();
  const q = buildQuery(roles.includes("admin"));
  return read(q);
}

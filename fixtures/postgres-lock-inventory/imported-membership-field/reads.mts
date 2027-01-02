import { read } from "@example/db";
import { buildQuery, getSession } from "./helpers.mts";

export function list() {
  const { session } = getSession();
  const q = buildQuery(session.roles.includes("admin"));
  return read(q);
}

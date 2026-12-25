// no-mistakes-disable-file postgres-sql-fragment-escape
import { ACTIVE } from "./fragments";
import { helper } from "./missing";

export function build(query: { append(part: unknown): void }) {
  query.append(ACTIVE);
  return helper(query);
}

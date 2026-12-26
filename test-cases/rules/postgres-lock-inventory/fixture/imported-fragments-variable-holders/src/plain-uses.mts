import { query } from "@example/db";
import {
  byIds,
  countMembers,
  listMembers,
  rowsIn,
  twinByIds,
  twinListMembers,
} from "./plain-helpers.mts";

declare const input: { ids: string[]; limit?: number; id: string };

// A variable of plain values is a scalar however it was built: a spread of
// plain arrays, a coalescing, a call, a template or a list of rows. Nothing
// in one looks like a fragment, so every use stays read, with either tag.
export async function plainValues() {
  const ids = [...new Set(input.ids)];
  await query(byIds(ids)); // CLEAN
  const conditional = [...(input.limit ? [input.id] : [])];
  await query(byIds(conditional)); // CLEAN
  const page = { limit: input.limit ?? 50 };
  await query(countMembers(page)); // CLEAN
  await query(listMembers(page)); // CLEAN
  const built = [input.id ?? "a"];
  await query(byIds(built)); // CLEAN
  const called = [String(input.id)];
  await query(byIds(called)); // CLEAN
  const templated = [`a:${input.id}`];
  await query(byIds(templated)); // CLEAN
  const inserted = [{ id: 1, name: "a" }];
  await query(rowsIn(inserted)); // CLEAN
  const stamped = { at: new Date(), limit: 50 };
  await query(listMembers(stamped)); // CLEAN
  const spread = { limit: 50, ...input };
  await query(listMembers(spread)); // CLEAN
  await query(twinByIds(ids)); // CLEAN
  await query(twinListMembers(page)); // CLEAN
}

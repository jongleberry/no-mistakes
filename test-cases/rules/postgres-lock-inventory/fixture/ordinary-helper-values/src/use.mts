import { query, sql } from "@example/db";
import { helper } from "./helpers.mts";

export async function read(req, items, load, flag) {
  const id = req.params.id;
  const date = new Date();
  const loaded = await load();
  const mapped = items.map(item => item.id);
  let page = 1;
  if (flag) page = req.page;
  await query(helper(id)); // CLEAN
  await query(helper(date)); // CLEAN
  await query(helper(loaded)); // CLEAN
  await query(helper(mapped)); // CLEAN
  await query(helper(page)); // CLEAN
  const options = { id, date, loaded, mapped, page };
  await query(helper(options.id)); // CLEAN
  await query(helper(loaded.size)); // CLEAN
}

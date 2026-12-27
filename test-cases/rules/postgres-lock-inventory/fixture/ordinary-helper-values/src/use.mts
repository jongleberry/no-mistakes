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

export async function logged(req) {
  console.log(req);
  await query(helper(req.params.id)); // CLEAN
}

export async function loggedUser(user) {
  console.log(user);
  await query(helper(user.id)); // CLEAN
}

export async function mapped(items) {
  items.map(item => item.id);
  await query(helper(items.length)); // CLEAN
}

export async function bound(db, text, user) {
  await db.query(text, [user.id]);
  await query(helper(user.id)); // CLEAN
}

export async function rows(result) {
  const row = result.rows[0];
  console.log(row);
  await query(helper(row.id)); // CLEAN
}

import {
  query as q,
  read as r,
  runCustom as c,
  write as w,
} from "@example/db";
import {
  query as oq,
  read as or_,
  runCustom as oc,
  write as ow,
} from "@example/other";

export async function runMatrixRenamed(dynamicSql: string) {
  await q("SELECT id FROM renamed_query_items");
  await r("SELECT id FROM renamed_read_orders");
  await w("INSERT INTO renamed_write_accounts (id) VALUES ($1)", [1]);
  await w(dynamicSql);
  await c("SELECT id FROM renamed_custom_events");

  await oq("SELECT id FROM ghost_renamed_query");
  await or_("SELECT id FROM ghost_renamed_read");
  await ow("INSERT INTO ghost_renamed_write (id) VALUES ($1)", [1]);
  await ow(dynamicSql);
  await oc("SELECT id FROM ghost_renamed_custom");
}

import sql from "sql-template-strings";

export const whole = sql`SELECT 1 FROM items item WHERE item.id = ${id} AND item.version = ${v}`;

export const split = sql`SELECT 1 FROM items item WHERE item.id = ${id} AND `
  .append(versionSql("item"))
  .append(sql` = ${v}`);

export const cte = sql`WITH page AS (SELECT items.id FROM items WHERE items.archived_at IS NULL AND `
  .append(filter)
  .append(sql`) SELECT id FROM page`);

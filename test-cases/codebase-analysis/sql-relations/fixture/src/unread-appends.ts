import sql from "sql-template-strings";
import { archivedSql, tableSql, TABLE } from "./versions";

export function returned(extra: Fragment) {
  return sql`DELETE FROM items WHERE id = `
    .append(extra)
    .append(sql` AND tag_id IN (SELECT id FROM tags WHERE name = `)
    .append(extra)
    .append(sql`)`);
}

export function later(extra: Fragment) {
  const query = sql`SELECT * FROM items i WHERE i.id IN (`;
  query.append(extra);
  query.append(sql`) AND i.owner_id IN (SELECT id FROM owners)`);
  return query;
}

export function nested(extra: Fragment) {
  const query = sql`SELECT * FROM items WHERE `;
  query.append(sql`EXISTS (SELECT 1 FROM labels WHERE `.append(extra).append(sql`)`));
  return query;
}

export function branches(ids: string[], archived: boolean) {
  const query = sql`SELECT * FROM items i WHERE i.id IN (`;
  for (const id of ids) {
    query.append(sql`${id}`);
  }
  if (archived) {
    query.append(archivedSql);
  }
  query.append(sql`) AND EXISTS (SELECT 1 FROM tags t WHERE t.item_id = i.id)`);
  return query;
}

export function started(extra: Fragment) {
  const query = sql`UPDATE items SET `.append(extra);
  query.append(sql` WHERE id IN (SELECT item_id FROM tags)`);
  return query;
}

export function reassigned(extra: Fragment) {
  let query = sql`SELECT * FROM items WHERE `;
  query.append(extra);
  return query;
}

export class Reader {
  query = sql`SELECT * FROM owners WHERE `;
  add(extra: Fragment) {
    this.query.append(extra);
  }
}

// The text of an imported name is in another file.
export function imported() {
  const query = sql`SELECT * FROM items i `;
  query.append(TABLE);
  query.append(sql` WHERE i.id IN (SELECT id FROM tags WHERE name = `);
  query.append(tableSql());
  query.append(sql`)`);
  return query;
}
export function named() { const query = sql`SELECT * FROM `; query.append(TABLE); return query; }
export const called = () => sql`SELECT * FROM `.append(tableSql()).append(sql` WHERE a = 1`);

export function known() {
  return sql`SELECT * FROM `.append(sql`items`);
}

export function multiline(extra: Fragment) {
  return sql`
    WITH page AS (
      SELECT i.id
      FROM items i
      WHERE i.owner_id = `
    .append(extra)
    .append(sql`
    )
    SELECT t.name
    FROM page
    JOIN tags t ON t.item_id = page.id`);
}

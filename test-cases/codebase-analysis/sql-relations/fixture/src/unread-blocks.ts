import sql from "sql-template-strings";
import { FILTER } from "./versions";

export function branch(flag: boolean, extra: Fragment) {
  if (flag) {
    const query = sql`SELECT * FROM items WHERE id IN (`;
    query.append(extra);
    query.append(sql`) AND owner_id IN (SELECT id FROM owners)`);
    run(query);
  }
}

export function loop(ids: string[], extra: Fragment) {
  for (const id of ids) {
    const query = sql`SELECT * FROM items WHERE id IN (`;
    query.append(extra);
    query.append(sql`) AND owner_id IN (SELECT id FROM owners WHERE id = ${id})`);
    run(query);
  }
}

export function switched(kind: string, extra: Fragment) {
  switch (kind) {
    case "block": {
      const query = sql`SELECT * FROM items WHERE id IN (`;
      query.append(extra);
      query.append(sql`) AND owner_id IN (SELECT id FROM owners)`);
      return query;
    }
    case "bare":
      const bare = sql`SELECT * FROM items WHERE id IN (`;
      bare.append(extra);
      bare.append(sql`) AND tag_id IN (SELECT id FROM tags)`);
      return bare;
  }
}

export function known(flag: boolean) {
  if (flag) {
    const query = sql`SELECT * FROM items WHERE id IN (`;
    query.append(sql`SELECT item_id FROM tags`);
    query.append(sql`) AND owner_id IN (SELECT id FROM owners)`);
    run(query);
  }
}

export function imported(flag: boolean) {
  if (flag) {
    const query = sql`SELECT * FROM items WHERE `;
    query.append(FILTER);
    query.append(sql` AND owner_id IN (SELECT id FROM owners)`);
    run(query);
  }
}

export function deeper(flag: boolean, ids: string[], extra: Fragment) {
  if (flag) {
    const query = sql`SELECT * FROM items WHERE id IN (`;
    for (const id of ids) {
      query.append(sql`${id},`);
    }
    if (extra) {
      query.append(sql`SELECT item_id FROM labels WHERE id = `);
    }
    query.append(sql`) AND owner_id IN (SELECT id FROM owners)`);
    run(query);
  }
}

export function siblings(flag: boolean, extra: Fragment) {
  if (flag) {
    const query = sql`SELECT * FROM items WHERE `;
    run(query);
  }
  if (extra) {
    const query = sql`SELECT * FROM owners WHERE id IN (`;
    query.append(extra);
    query.append(sql`) AND tag_id IN (SELECT id FROM tags)`);
    run(query);
  }
}

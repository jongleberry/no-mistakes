import sql from "sql-template-strings";

export function inBody(flag: boolean) {
  const query = sql`/* items */ `;
  query.append(sql`SELECT item.id, `).append(flag ? sql`TRUE` : sql`FALSE`).append(sql` AS ok
    FROM items item WHERE item.id = 1`);
  return query;
}

export function inCallback(ids: string[], flag: boolean) {
  const query = sql`/* items */ `;
  ids.forEach((id, index) => {
    if (index) query.append(" UNION ALL ");
    query.append(sql`SELECT item.id, `).append(flag ? sql`TRUE` : sql`FALSE`).append(sql` AS ok
      FROM items item WHERE item.id = ${id}`);
  });
  return query;
}

export function inLoop(ids: string[]) {
  const query = sql`/* tags */ `;
  for (const id of ids) {
    query.append(sql`SELECT tag.id, `);
    if (id) {
      query.append(sql`tag.name, `);
    }
    query.append(sql`1 AS one FROM tags tag WHERE tag.id = ${id}`);
  }
  return query;
}

export function inBranches(flag: boolean, extra: Fragment) {
  const query = sql`SELECT 1 `;
  if (flag) {
    query.append(sql`FROM owners WHERE id IN (`).append(extra).append(sql`)`);
  } else {
    query.append(sql`FROM labels WHERE id IN (`).append(extra).append(sql`)`);
  }
  return query;
}

// The table expression is in the text the callback adds to, so it is no relation.
export function tableExpression(ids: string[]) {
  const query = sql`WITH page AS (SELECT id FROM items) `;
  ids.forEach((id) => {
    query.append(sql`SELECT `).append(id).append(sql` AS ok FROM page`);
  });
  return query;
}

export function onLet(extra: Fragment) {
  let query = sql`/* owners */ `;
  query.append(sql`SELECT owner.id, `).append(extra).append(sql` AS ok FROM owners owner`);
  return query;
}

export function onParameter(query: Fragment, extra: Fragment) {
  query.append(sql`SELECT label.id, `).append(extra).append(sql` AS ok FROM labels label`);
}

// Two callbacks that each add a part of their own are not one statement.
export function siblings(ids: string[], names: string[]) {
  const query = sql`SELECT 1 `;
  ids.forEach((id) => query.append(sql`FROM items WHERE id = ${id} AND `));
  names.forEach((name) => query.append(sql`FROM tags WHERE name = ${name} AND `));
  return query;
}

// The update runs after the body, so the two never read `FROM ownersSELECT`.
export function inUpdate(extra: Fragment) {
  const query = sql`/* owners */ `;
  for (let index = 0; index < 1; query.append(sql` FROM owners`)) {
    query.append(sql`SELECT id, `).append(extra);
  }
  return query;
}

// Nothing here is SQL.
export function onOther(list: HTMLElement, form: FormData) {
  list.append("SELECT id FROM ").append("nothing");
  form.append("query", "SELECT id FROM nothing");
}

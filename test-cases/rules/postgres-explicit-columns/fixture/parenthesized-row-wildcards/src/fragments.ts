import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function fragmentRelationRowNarrowed(extra?: SQLStatement) {
  const q = sql`WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (w).* FROM widgets AS w) SELECT id`;
  if (extra) q.append(extra);
  q.append(sql` FROM forwarded`);
  return query(q);
}

export function fragmentRowConstructorWidth(extra?: SQLStatement) {
  const q = sql`WITH seed AS (SELECT * FROM widgets), forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT (ROW(NULL::uuid, 'label'::text)).*) SELECT id`;
  if (extra) q.append(extra);
  q.append(sql` FROM forwarded`);
  return query(q);
}

export function fragmentTokenFallbackRelationRow(extra?: SQLStatement) {
  const q = sql`SELECT (w).* FROM widgets AS w WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentTokenFallbackRowConstructor(extra?: SQLStatement) {
  const q = sql`WITH seed AS (SELECT * FROM widgets) SELECT (ROW(NULL::uuid, 'label'::text)).*`;
  if (extra) q.append(extra);
  q.append(sql` FROM seed`);
  return query(q);
}

export function fragmentWrappedSelectItems(extra?: SQLStatement) {
  const q = sql`SELECT id`;
  if (extra) q.append(extra);
  q.append(sql`, (w).*`);
  q.append(sql`, (ROW(NULL::uuid, 'label'::text)).*`);
  q.append(sql` FROM widgets AS w`);
  return query(q);
}

export function fragmentStaticCast(extra?: SQLStatement) {
  const q = sql`SELECT (w::widgets).* FROM widgets AS w WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentUnrecognizedExpr(extra?: SQLStatement) {
  const q = sql`SELECT (make_row()).* FROM widgets AS w WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentColumnShadowsAlias(extra?: SQLStatement) {
  const q = sql`SELECT (address).* FROM contacts AS address WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentParenthesizedIdentUncatalogedPeer(extra?: SQLStatement) {
  const q = sql`SELECT (w).* FROM widgets AS w JOIN uncataloged AS u ON u.id = w.id WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentExplicitColumnAlias(extra?: SQLStatement) {
  const q = sql`SELECT (w).* FROM widgets AS w(w, label) WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentColumnShadowsDerivedAlias(extra?: SQLStatement) {
  const q = sql`SELECT (payload).* FROM envelopes, (SELECT 1 AS a) AS payload WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentColumnAliasList(extra?: SQLStatement) {
  const q = sql`SELECT (address).* FROM contacts AS address(id, renamed_addr) WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentLateralCorrelatedColumn(extra?: SQLStatement) {
  const q = sql`SELECT p.* FROM envelopes CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS p WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentDerivedPartialAlias(extra?: SQLStatement) {
  const q = sql`SELECT (payload).* FROM contacts AS payload CROSS JOIN (SELECT id, payload FROM envelopes) AS e(renamed_id) WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentStaticCastNarrowed(extra?: SQLStatement) {
  const q = sql`WITH c AS (SELECT (w::widgets).* FROM widgets AS w) SELECT id`;
  if (extra) q.append(extra);
  q.append(sql` FROM c`);
  return query(q);
}

export function fragmentLateralInnerTableColumnShadowsOuterNonTable(extra?: SQLStatement) {
  const q = sql`SELECT p.* FROM contacts CROSS JOIN LATERAL (SELECT (address).* FROM shadow_envelopes AS s) AS p WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentLateralInnerNonTableColumnShadowsOuterTable(extra?: SQLStatement) {
  const q = sql`SELECT p.* FROM envelopes CROSS JOIN LATERAL (SELECT (payload).* FROM shadow_envelopes AS s) AS p WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentLateralInnerBaseAliasShadowsOuterDerived(extra?: SQLStatement) {
  const q = sql`SELECT p.* FROM (SELECT 1 AS a) AS w CROSS JOIN LATERAL (SELECT (w).* FROM widgets AS w) AS p WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

export function fragmentDerivedStaticCastSourceWildcard(extra?: SQLStatement) {
  const q = sql`SELECT id FROM (SELECT (d::widgets).* FROM (SELECT * FROM widgets) AS d) AS s WHERE 1 = 1`;
  if (extra) q.append(extra);
  return query(q);
}

import { query, sql } from "@example/db";

export function nested(tenantId: number) {
  return [
    query(sql`SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.tenant_id = ${tenantId}) AS k`),
    query(sql`SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON j.tenant_id = sql_placeholder_1) AS k`),
    query(sql`SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN LATERAL (SELECT j.tenant_id AS copied) t ON j.tenant_id = t.copied) AS k`),
  ];
}

export function reversed(tenantId: number) {
  return query(sql`SELECT * FROM ((items i CROSS JOIN logs l) AS j JOIN tags t ON ${tenantId} = j.tenant_id) AS k`);
}

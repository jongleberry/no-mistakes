import { query } from "./db";

export function createPartition(schema: string, day: string) {
  const next = new Date(Date.parse(day) + 86400000).toISOString().slice(0, 10);
  query(`CREATE TABLE ${schema}.daily PARTITION OF ${schema}.events
    FOR VALUES FROM (MINVALUE) TO ('${next}')`);
}

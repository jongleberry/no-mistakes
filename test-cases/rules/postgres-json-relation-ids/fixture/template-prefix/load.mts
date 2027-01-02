import { query } from "@example/db";

export function load(items: number[]) {
  const rows: string[] = [];
  const values: number[] = [];
  for (const item of items) {
    values.push(item);
    const slot = values.length;
    rows.push(`($${slot}::integer)`);
  }
  const batch = `WITH input(slot) AS (VALUES ${rows.join(", ")})`;
  query(`/* load */ ${batch} INSERT INTO trays (slot) SELECT slot FROM input`, values);
  query(`${batch} UPDATE trays SET details = $1`, values);
}

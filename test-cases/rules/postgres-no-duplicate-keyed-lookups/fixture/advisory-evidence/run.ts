import { begin, query } from "@example/db";
import { label } from "./fragment";

void query(`SELECT (SELECT d.zone FROM depots d WHERE d.id = p.depot),
  ${label()} FROM parcels p`);
void query(`SELECT ${label()}, ${label()} FROM parcels p`);

export async function reserve(options: unknown) {
  const tx = await begin();
  await tx("LOCK TABLE depots IN SHARE MODE");
  await tx("SELECT id FROM depots WHERE id = $1 FOR UPDATE", [1]);
  await tx("INSERT INTO parcels (depot) VALUES ($1)", [1]);
  await query("SELECT id FROM parcels FOR UPDATE", options);
}

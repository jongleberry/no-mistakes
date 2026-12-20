import { query } from "@example/db";
import { canopy } from "./canopy";

export function pick(season: string) {
  return query(`WITH crop AS MATERIALIZED (
    SELECT tag FROM vines WHERE ${canopy({ bare: season === "winter" })}
  ) SELECT * FROM crop CROSS JOIN LATERAL (SELECT crop.tag) x`);
}

export function unknown(raw: string) {
  return query(raw);
}

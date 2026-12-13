import { query } from "./db";

function buildLookup() {
  return "SELECT p.id FROM public.parcels_203002 AS p WHERE p.id::text = $1";
}

export async function directLookup(id: string) {
  await query("SELECT p.id FROM public.parcels_203002 AS p WHERE p.id::text = $1", [id]);
}

export async function recoveredLookup(id: string) {
  await query(buildLookup(), [id]);
}

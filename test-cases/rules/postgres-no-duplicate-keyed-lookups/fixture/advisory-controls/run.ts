import { query as run } from "@example/db";
import { fragment } from "./missing";

void run(fragment());
export async function dynamic(enabled: boolean, text: string) {
  let lookup = "SELECT 1";
  if (enabled) lookup = text;
  await run(lookup);
  await run?.(text);
}
export function shadow(run: (text: string) => void) {
  run("SELECT id FROM parcels FOR UPDATE");
}
void run("UPDATE parcels SET depot = $1 WHERE EXISTS (SELECT 1 FROM depots FOR UPDATE)");

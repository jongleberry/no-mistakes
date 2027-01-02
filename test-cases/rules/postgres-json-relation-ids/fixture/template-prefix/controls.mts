import { query as send } from "@example/db";
import { head as absent } from "./missing.mjs";

export function controls(items: number[], input?: { head: string }) {
  const rows: string[] = [];
  for (const item of items) rows.push(`($${1}::integer, $${2})`);
  const head = `WITH input(a, b) AS (VALUES ${rows.join(", ")})`;
  send(`${head} SELECT a FROM input`);
  send(`${head} SELECT a FROM input; UPDATE trays SET details = ${value()}`);
  send(`${head} SELECT a FROM input; ${unknown()}`);
  send(`${absent} SELECT 1`);
  function shadow(head: string) {
    send(`${head} SELECT 1`);
  }
  let current = head;
  if (input) current = input.head;
  send(`${current} SELECT 1`);
  send(`${input ? head : unknown()} SELECT 1`);
  send(`${input?.head ?? head} SELECT 1`);
  return shadow;
}

export function escaped(items: number[]) {
  const rows: string[] = [];
  const alias = rows;
  for (const item of items) rows.push(`($${1})`);
  alias.push(unknown());
  const head = `WITH input(a) AS (VALUES ${rows.join(", ")})`;
  send(`${head} SELECT a FROM input`);
}

send("UPDATE trays SET details = jsonb_build_object('trayId', 7)");

export function unsafeRows(index: string, extra: boolean) {
  const dynamic: string[] = [];
  dynamic.push(`($${index})`);
  const unknownSlot = `WITH sample(slot) AS (VALUES ${dynamic.join(",")})`;
  send(`${unknownSlot} SELECT * FROM sample`);

  const statements: string[] = [];
  for (let n = 0; n < 2; n++) statements.push(`($${1})) SELECT 1; UPDATE trays SET details = to_jsonb(2) --`);
  const multiple = `WITH sample(slot) AS (VALUES ${statements.join(",")})`;
  send(`${multiple} SELECT * FROM sample`);

  const valid: string[] = [];
  for (let n = 0; n < 2; n++) valid.push(`($${1})`);
  const batch = `WITH sample(slot) AS (VALUES ${valid.join(",")})`;
  send(`${batch} SELECT * FROM sample ${extra ? unknown() : ""}`);
  send(`${batch} INSERT INTO trays (slot) SELECT * FROM sample ON CONFLICT (slot) DO UPDATE SET details = $1`);
  send(`${batch} SELECT * FROM sample WHERE slot = $${1 + 2}`);
}

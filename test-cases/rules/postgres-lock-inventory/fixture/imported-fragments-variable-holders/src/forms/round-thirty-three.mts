import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL, SHADOWED } from "../spread-fragments.mts";

// A rest binding collects the positions past the named ones into an array
// whose elements alias what the source holds: the mutation through one of
// them reaches the captured holder exactly as a direct copy's does.
export async function arrayRestDestructuringMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const [...copies] = [options];
  copies[0].filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function arrayRestDestructuringPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const [...copies] = [options];
  void copies;
  await run();
}

// A spread may supply the destructured key, so the copy shares what the
// spread's operand holds exactly as a direct property's source does.
export async function spreadSuppliedPropertyMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  const { options: copy } = { ...{ options } };
  copy.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the sharing without mutation is
// precisely what the edges exist to leave exact.
export async function spreadSuppliedPropertyPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  const { options: copy } = { ...{ options } };
  void copy;
  await run();
}

// A nested binding shadowing the exported mutable one cannot reach the
// module scope: the export stays the scalar its initializer binds, so the
// importer's query keeps the exact lock its real fragment answers.
export async function exportShadowedAssignmentExact() {
  await query(filtered({ filter: ACTIVE_LOCKED, limit: SHADOWED })); // LOCK
  await query(sql`SELECT ${SHADOWED}`);
}

import { query } from "@example/db";
import { filtered, validate } from "./helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "./values.mts";

export async function validated() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options));
  }
  const checked = validate(options);
  checked.filter = PLAIN_TAIL;
  await run();
}

export function jobs() {
  let options = { filter: PLAIN_TAIL };
  const stable = { filter: ACTIVE_LOCKED };
  class Job {
    static initial = query(filtered(options));
    result = query(filtered(options));
    fixed = query(filtered(stable));
  }
  options = { filter: ACTIVE_LOCKED };
  return new Job();
}

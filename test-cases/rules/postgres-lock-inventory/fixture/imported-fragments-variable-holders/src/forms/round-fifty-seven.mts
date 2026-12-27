import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A rest parameter destructures the arguments array exactly as any pattern
// does: the argumentless call runs out of arguments, so the default
// evaluates and the copy shares its object.
export async function restParameterDefaultShares() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  function clear(...[copy = options]) {
    copy.filter = PLAIN_TAIL;
  }
  clear();
  await run();
}

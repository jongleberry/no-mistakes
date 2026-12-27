import { query } from "@example/db";
import { filtered } from "../helpers.mts";
import { ACTIVE_LOCKED } from "../spread-fragments.mts";

// A function declaration inside a sibling binds in the sibling, never at
// module scope: the imported helper of the same name is still what the
// deferred call reads, so the exact lock survives.
export async function nestedDeclarationStaysInSibling() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  function sibling() {
    function filtered() {
      return null;
    }
    void filtered;
  }
  void sibling;
  await run();
}

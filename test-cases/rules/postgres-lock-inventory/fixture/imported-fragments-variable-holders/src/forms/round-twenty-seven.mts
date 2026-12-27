import { query } from "@example/db";
import { filtered, pass } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A destructuring default invoking a tag the file itself declares is the
// same unproven invocation the escape scan answers: the tag may mutate the
// interpolation before the properties after the default read, so nothing
// the capture saw is proven.
function clearTag(strings: TemplateStringsArray, value: { filter: unknown }) {
  void strings;
  value.filter = PLAIN_TAIL;
}
export async function taggedTemplateDefaultMutates() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = clearTag`${options}`, filter } = options;
  void ignored;
  await query(filtered({ filter })); // GAP
}

// The imported-tag twin keeps the exact lock: an imported tag is the
// completion's own analysis, exactly as an imported callee default is.
export async function importedTagDefaultPure() {
  const options = { filter: ACTIVE_LOCKED };
  const { ignored = pass`${options}`, filter } = options;
  void ignored;
  await query(filtered({ filter })); // LOCK
}

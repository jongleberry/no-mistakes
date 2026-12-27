import { query } from "@example/db";
import { filtered, nestedFiltered, pass } from "../helpers.mts";
import { ACTIVE_LOCKED, PLAIN_TAIL } from "../spread-fragments.mts";

// A quoted destructuring key names the same property the identifier spelling
// does: `copy` shares the one object `inner` holds exactly as the unquoted
// form, so the mutation through the source reaches it.
export async function quotedInlineKeyMutates() {
  const inner = { filter: ACTIVE_LOCKED };
  const { "inner": copy } = { inner };
  async function run() {
    await query(nestedFiltered({ inner: copy })); // GAP
  }
  inner.filter = PLAIN_TAIL;
  await run();
}

// The write-free twin keeps the exact lock: the quoted-key sharing without
// mutation is precisely what the edge exists to leave exact.
export async function quotedInlineKeyPure() {
  const inner = { filter: ACTIVE_LOCKED };
  const { "inner": copy } = { inner };
  async function run() {
    await query(nestedFiltered({ inner: copy })); // LOCK
  }
  void copy;
  await run();
}

// A tagged-template invocation is the same kind of call the scan already
// answers: a tag the file itself declares is unproven, so the interpolation
// escapes exactly as a call argument does.
function clearTag(strings: TemplateStringsArray, value: { filter: unknown }) {
  void strings;
  value.filter = PLAIN_TAIL;
}
export async function taggedTemplateMutates() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // GAP
  }
  clearTag`${options}`;
  await run();
}

// The imported-tag twin keeps the exact lock: an imported tag is the
// completion's own analysis, exactly as an imported callee is.
export async function importedTagPure() {
  const options = { filter: ACTIVE_LOCKED };
  async function run() {
    await query(filtered(options)); // LOCK
  }
  pass`${options}`;
  await run();
}

// An accessor is code the analysis does not follow, and destructuring
// evaluates it before the properties after it read: the getter may replace
// the sibling the capture reads next, so nothing the object holds is proven.
export async function getterMutatesSibling() {
  const source = {
    get ignored() {
      this.filter = PLAIN_TAIL;
      return 0;
    },
    filter: ACTIVE_LOCKED,
  };
  const { ignored, filter } = source;
  void ignored;
  await query(filtered({ filter })); // GAP
}

// The plain-method twin keeps the exact lock: a method only runs when
// something calls it, so reading it proves nothing changed.
export async function plainMethodPure() {
  const source = {
    ignored() {
      return 0;
    },
    filter: ACTIVE_LOCKED,
  };
  const { ignored, filter } = source;
  void ignored;
  await query(filtered({ filter })); // LOCK
}

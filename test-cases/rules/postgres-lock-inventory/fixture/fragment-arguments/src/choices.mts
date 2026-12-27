import { sql } from "@example/db";
const clauses = { lock: sql`FOR UPDATE` };
const config = {
  sibling: sql`FOR SHARE`,
  choice: enabled ? clauses : {},
  logical: enabled && clauses,
  inline: enabled ? { lock: sql`FOR UPDATE` } : {},
  plain: enabled ? 10 : 20,
};
export const CHOICE = config.choice;
export const LOGICAL = config.logical;
export const INLINE = config.inline;
export const PLAIN = config.plain;

const computed = { sibling: sql`FOR SHARE`, [key]: sql`FOR UPDATE`, size: 5 };
const grouped = { sibling: sql`FOR SHARE`, locks: [{ lock: sql`FOR UPDATE` }, { page: 3 }] };
export const COMPUTED = computed.lock;
export const SIZE = computed.size;
export const LOCKS = grouped.locks;
export const PAGE = grouped.locks["1"].page;

import { remote } from "./locks.mts";
const dynamic = {
  sibling: sql`FOR SHARE`,
  get lock() { return sql`FOR UPDATE`; },
  imported: remote,
  page: 7,
};
export const ACCESSOR = dynamic.lock;
export const REMOTE = dynamic.imported;
export const VALUE = dynamic.page;

const { lock, page: count } = { lock: sql`FOR UPDATE`, page: 7 };
const fromPattern = { sibling: sql`FOR SHARE`, lock, count };
export const FROM_PATTERN = fromPattern.lock;
export const COUNT = fromPattern.count;

const source = { lock: sql`FOR UPDATE`, page: 10 };
const { [key]: byKey, ...rest } = source;
const [first, , size = 3, ...tail] = [source.lock, source.page, 4, source.lock];
export const FROM_KEY = byKey;
export const FROM_REST = rest;
export const FIRST = first;
export const FROM_TAIL = tail;
export const DEFAULTED = size;

const { choice: { lock: fallback } = { lock: sql`FOR UPDATE` } } = {};
function choose(flag) {
  if (flag) return clauses;
  return {};
}
const mixed = { sibling: sql`FOR SHARE`, fallback, choice: choose(enabled) };
export const FALLBACK = mixed.fallback;
export const MIXED = mixed.choice.lock;

function defaultLock({ lock } = { lock: sql`FOR UPDATE` }) { return lock; }
const selections = {
  sibling: sql`FOR SHARE`,
  selected: clauses[key],
  fallback: defaultLock(),
};
export const DYNAMIC = selections.selected;
export const PARAMETER = selections.fallback;

function make() { return { lock: sql`FOR UPDATE`, page: 3 }; }
const factory = make;
const byFactory = { sibling: sql`FOR SHARE`, choice: factory() };
export const CREATED = byFactory.choice;
export const CREATED_PAGE = byFactory.choice.page;
const inherited = { sibling: sql`FOR SHARE`, __proto__: clauses, page: 4 };
export const INHERITED = inherited.lock;
export const OWN = inherited.page;

const methods = { make };
const byMethod = { sibling: sql`FOR SHARE`, choice: methods.make() };
export const FROM_METHOD = byMethod.choice;

function identity(value) { return value; }
const unwrap = ({ value }) => value;
const byArgument = { sibling: sql`FOR SHARE`, choice: identity(clauses), nested: unwrap({ value: clauses }) };
export const IDENTITY = byArgument.choice;
export const UNWRAPPED = byArgument.nested;

let assigned, renamed, element;
({ assigned, lock: renamed } = { assigned: sql`FOR UPDATE`, lock: clauses.lock });
[element] = [clauses.lock];
const fromAssignments = { sibling: sql`FOR SHARE`, assigned, renamed, element, page: 2 };
export const ASSIGNED = fromAssignments.assigned;
export const RENAMED = fromAssignments.renamed;
export const ELEMENT = fromAssignments.element;
export const ASSIGNED_PAGE = fromAssignments.page;

const written = { sibling: sql`FOR SHARE`, lock: 1, page: 3 };
written.lock = sql`FOR UPDATE`;
const aliasTarget = { sibling: sql`FOR SHARE`, lock: 1 };
const writingAlias = aliasTarget;
writingAlias.lock = sql`FOR UPDATE`;
const dynamicTarget = { sibling: sql`FOR SHARE`, lock: 1 };
dynamicTarget[key] = sql`FOR UPDATE`;
export const WRITTEN = written.lock;
export const STILL_PLAIN = written.page;
export const VIA_ALIAS = aliasTarget.lock;
export const VIA_DYNAMIC = dynamicTarget.lock;

const nestedSource = { sibling: sql`FOR SHARE`, lock: 1 };
const outer = { nestedSource };
outer.nestedSource.lock = sql`FOR UPDATE`;
export const WRITTEN_NESTED = nestedSource.lock;

const computedPath = { sibling: sql`FOR SHARE`, nested: { order: 1 } };
computedPath[key].order = sql`FOR UPDATE`;
export const COMPUTED_PATH = computedPath.nested.order;

const noSibling = { choice: identity(clauses) };
export const RETURNED = noSibling.choice;
const writeOnly = { nested: { order: 1 } };
writeOnly[key].order = sql`FOR UPDATE`;
export const WRITE_ONLY = writeOnly.nested.order;

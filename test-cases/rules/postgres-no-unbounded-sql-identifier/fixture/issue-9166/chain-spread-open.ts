// Optional-chain reads and spread-copy member reads of an open type. Every
// query in this file is reported except the overrideClosed and
// spreadOverrideBeforeClosedLate controls, whose literal properties after
// the spread decide the member.
import { query } from '@example/db';
import { IMPORTED_ANNOTATED_KEYS, IMPORTED_NO_AS_CONST } from './widened-objects';

interface OpenPage {
  sort: string;
}
interface OpenOptions {
  sort: string;
  page?: OpenPage;
  other: OpenPage;
}

export function chainDirect(options: OpenOptions) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.sort}`);
}

export function chainCopy(options: OpenOptions) {
  const sort = options.page?.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function chainAliased(options: OpenOptions) {
  const page = options.page;
  const sort = page?.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function spreadCopy(options: OpenOptions) {
  const all = { ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadCopyMember(options: OpenOptions) {
  const all = { ...options };
  const sort = all.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function spreadAfterLiteral(options: OpenOptions) {
  const all = { sort: 'name', ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadSeveral(options: OpenOptions) {
  const all = { ...options.other, ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadSeveralLate(options: OpenOptions) {
  const all = { ...options, ...options.other };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

// The literal property after every spread decides the member, so this control
// stays silent even though the type is open.
export function overrideClosed(options: OpenOptions) {
  const all = { ...options, sort: 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function chainComputed(options: OpenOptions) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.['sort']}`);
}

export function chainNonNull(options: OpenOptions) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.sort!}`);
}

export function spreadOverrideBeforeClosedLate(options: OpenOptions) {
  const all = { ...options, sort: 'name', ...{ sort: 'created_at' as const } };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadOverrideBeforeOpenLate(options: OpenOptions) {
  const all = { ...{ sort: 'created_at' as const }, sort: 'name', ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

const ALLOWED = ['name', 'created_at'];

export function nonMatchingPresenceGuard(o: OpenOptions, flag: boolean) {
  if (flag && !ALLOWED.includes(o.page?.sort as string)) {
    throw new Error('bad sort');
  }
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

const USERS = 'users';

export function envInSpreadWhere(o: { id: string }) {
  const all = { ...o, id: process.env.ID };
  return query(`SELECT id FROM ${USERS} WHERE id = ${all.id}`);
}

const NO_AS_CONST = { name: 'name', created: 'created_at' };
const ANNOTATED_VALUES: Record<string, string> = { name: 'name' };
const CAST_VALUES = { name: 'name' } as Record<string, string>;
const ANNOTATED_KEYS: Record<string, string> = { a: 'a' };
const CAST_KEYS = { a: 'a' } as Record<string, string>;

export function objectValuesNoAsConst(col: (typeof NO_AS_CONST)[keyof typeof NO_AS_CONST]) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function objectValuesAnnotated(col: (typeof ANNOTATED_VALUES)[keyof typeof ANNOTATED_VALUES]) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function objectValuesCast(col: (typeof CAST_VALUES)[keyof typeof CAST_VALUES]) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function objectValuesImportedNoAsConst(
  col: (typeof IMPORTED_NO_AS_CONST)[keyof typeof IMPORTED_NO_AS_CONST],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function keyofAnnotated(col: keyof typeof ANNOTATED_KEYS) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function keyofCast(col: keyof typeof CAST_KEYS) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function keyofImportedAnnotated(col: keyof typeof IMPORTED_ANNOTATED_KEYS) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

const CAST_PROP_VALUES = { name: 'name' as string } as const;
const TYPED_FROZEN_KEYS = Object.freeze<Record<string, number>>({ name: 1 });
const TYPED_FROZEN_VALUES = Object.freeze<Record<string, string>>({ name: 'name' } as const);
const OPEN_DEFAULTS = { sort: 'name' };

function copySpread(options: OpenOptions) {
  return { ...options };
}

function mergeSpread(options: OpenOptions) {
  return { ...OPEN_DEFAULTS, ...options };
}

export function objectValuesCastProp(
  col: (typeof CAST_PROP_VALUES)[keyof typeof CAST_PROP_VALUES],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function keyofTypedFrozen(col: keyof typeof TYPED_FROZEN_KEYS) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function objectValuesTypedFrozen(
  col: (typeof TYPED_FROZEN_VALUES)[keyof typeof TYPED_FROZEN_VALUES],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function helperSpreadCopy(options: OpenOptions) {
  const copied = copySpread(options);
  const sort = copied.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function helperSpreadMerge(options: OpenOptions) {
  const merged = mergeSpread(options);
  const sort = merged.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

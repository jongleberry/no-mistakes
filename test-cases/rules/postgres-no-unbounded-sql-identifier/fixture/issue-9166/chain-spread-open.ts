// Optional-chain reads and spread-copy member reads of an open type. Every
// query in this file is reported except the overrideClosed and
// spreadOverrideBeforeClosedLate controls, whose literal properties after
// the spread decide the member.
import { query } from '@example/db';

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

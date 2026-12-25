// The closed twin of `chain-spread-open.ts`: the declared type closes every
// member, so no query in this file is reported.
import { query } from '@example/db';

interface Page {
  sort: 'name' | 'created_at';
}
interface Options {
  sort: 'name' | 'created_at';
  page?: Page;
  other: Page;
}

export function chainDirect(options: Options) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.sort}`);
}

export function chainCopy(options: Options) {
  const sort = options.page?.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function chainAliased(options: Options) {
  const page = options.page;
  const sort = page?.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function spreadCopy(options: Options) {
  const all = { ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadCopyMember(options: Options) {
  const all = { ...options };
  const sort = all.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function spreadAfterLiteral(options: Options) {
  const all = { sort: 'name', ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadSeveral(options: Options) {
  const all = { ...options.other, ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadSeveralLate(options: Options) {
  const all = { ...options, ...options.other };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function overrideClosed(options: Options) {
  const all = { ...options, sort: 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function chainComputed(options: Options) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.['sort']}`);
}

export function chainNonNull(options: Options) {
  return query(`SELECT id FROM users ORDER BY ${options.page?.sort!}`);
}

export function spreadOverrideBeforeClosedLate(options: Options) {
  const all = { ...options, sort: 'name', ...{ sort: 'created_at' as const } };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function spreadOverrideBeforeOpenLate(options: Options) {
  const all = { ...{ sort: 'created_at' as const }, sort: 'name', ...options };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

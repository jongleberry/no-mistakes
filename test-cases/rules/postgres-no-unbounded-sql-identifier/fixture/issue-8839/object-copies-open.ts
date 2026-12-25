// The open twin of `object-copies.ts`: every function is reported.
import { query } from '@example/db';

interface OpenPage {
  sort: string;
}
interface OpenOptions {
  page?: OpenPage;
  other: OpenPage;
}
const DEFAULT = { sort: 'name' } as const;

export function nullishLiteral(options: OpenOptions) {
  const page = options.page ?? { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function nullishName(options: OpenOptions) {
  const page = options.page ?? DEFAULT;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function nullishBoth(options: OpenOptions) {
  const page = options.page ?? options.other;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function orLiteral(options: OpenOptions) {
  const page = options.page || { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function ternaryLiteral(options: OpenOptions, flag: boolean) {
  const page = flag ? options.other : { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function ternaryInFallback(options: OpenOptions, flag: boolean) {
  const page = options.page ?? (flag ? options.other : DEFAULT);
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternDefault(options: OpenOptions) {
  const { page = DEFAULT } = options;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternOfFallback(options: OpenOptions) {
  const { sort } = options.page ?? DEFAULT;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternOfTernary(options: OpenOptions, flag: boolean) {
  const { sort } = flag ? options.other : DEFAULT;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function memberOfFallback(options: OpenOptions) {
  const sort = (options.page ?? options.other).sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectField(options: OpenOptions) {
  const all = { page: options.page ?? DEFAULT };
  const sort = all.page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function returnedField(options: OpenOptions) {
  const pick = () => ({ page: options.other });
  const sort = pick().page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectWrittenAgain(options: OpenOptions) {
  let page = options.other;
  if (options.page) page = options.page;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectFilled(options: OpenOptions) {
  let page = options.page;
  page ??= options.other;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

// `replace` can put an open object in `page` before the query.
export function replacedByFunction(options: { page: { sort: 'name' } }, input: any) {
  var page = options.page;
  replace();
  const sort = page.sort;
  query(`SELECT id FROM users ORDER BY ${sort}`);
  function replace() {
    page = input;
  }
}

// One open side is enough.
export function oneOpenSide(options: { closed?: { sort: 'name' }; open: OpenPage }) {
  const page = options.closed ?? options.open;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

// A declared type closes the member through every copy of its object. The twin
// with an open type is `object-copies-open.ts`, form by form.
import { query } from '@example/db';

interface Page {
  sort: 'name' | 'created_at';
}
interface Options {
  page?: Page;
  other: Page;
}
const DEFAULT = { sort: 'name' } as const;

export function nullishLiteral(options: Options) {
  const page = options.page ?? { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function nullishName(options: Options) {
  const page = options.page ?? DEFAULT;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function nullishBoth(options: Options) {
  const page = options.page ?? options.other;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function orLiteral(options: Options) {
  const page = options.page || { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function ternaryLiteral(options: Options, flag: boolean) {
  const page = flag ? options.other : { sort: 'name' };
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function ternaryInFallback(options: Options, flag: boolean) {
  const page = options.page ?? (flag ? options.other : DEFAULT);
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternDefault(options: Options) {
  const { page = DEFAULT } = options;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternOfFallback(options: Options) {
  const { sort } = options.page ?? DEFAULT;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function patternOfTernary(options: Options, flag: boolean) {
  const { sort } = flag ? options.other : DEFAULT;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function memberOfFallback(options: Options) {
  const sort = (options.page ?? options.other).sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectField(options: Options) {
  const all = { page: options.page ?? DEFAULT };
  const sort = all.page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function returnedField(options: Options) {
  const pick = () => ({ page: options.other });
  const sort = pick().page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectWrittenAgain(options: Options) {
  let page = options.other;
  if (options.page) page = options.page;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function objectFilled(options: Options) {
  let page = options.page;
  page ??= options.other;
  const sort = page.sort;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

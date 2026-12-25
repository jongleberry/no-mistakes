// The clean twin of `other-writes-open.ts`: what the local starts with and what
// is added to it are both closed or checked.
import { query } from '@example/db';

const COLUMNS = ['name', 'created_at'];

export function closedAppended(options: { sort: 'name' | 'created_at' }) {
  let column = options.sort;
  column += ' DESC';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function closedFilled(options: { sort?: 'name' | 'created_at' }) {
  let column = options.sort;
  column ??= 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function closedOr(options: { sort?: 'name' | 'created_at' }) {
  let column = options.sort;
  column ||= 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function closedLoop(options: { sort: 'name' | 'created_at' }) {
  let column = options.sort;
  for (column of ['name'] as const) console.log(column);
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function checkedThenAppended(options: { sort: string; desc: boolean }) {
  let column = COLUMNS.includes(options.sort) ? options.sort : 'name';
  if (options.desc) column += ' DESC';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function checkedPatternAppended(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  let { sort } = options;
  sort += ' DESC';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function filledThenChecked(options: { sort?: string }) {
  let column = options.sort;
  column ??= 'name';
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function patternFilledThenChecked(options: { sort?: string }) {
  let { sort } = options;
  sort ||= 'name';
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function replacedAfterAppend(options: { sort: string }) {
  let column = 'name';
  column += options.sort;
  console.log(column);
  column = 'created_at';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function literalAppended(flag: boolean) {
  let column = 'name';
  if (flag) column += ' DESC';
  column += ', id';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function placeholderText(options: { name?: string }) {
  let where = 'true';
  const values: unknown[] = [];
  if (options.name) {
    values.push(options.name);
    where += ` AND name = $${values.length}`;
  }
  return query(`SELECT id FROM users WHERE ${where}`, values);
}

// The write stands in the arm that never runs before the query.
export function writtenInOtherArm(sort: string) {
  if (!COLUMNS.includes(sort)) {
    sort = 'name';
    console.log(sort);
  } else {
    query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function checkedInLaterFunction() {
  let column = 'name';
  const show = () => query(`SELECT id FROM users ORDER BY ${column}`);
  const choose = (value: string) => {
    if (COLUMNS.includes(value)) column = value;
  };
  return { show, choose };
}

// Taking a member out with a pattern keeps the check of that member.
export function checkedConstPattern(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  const { sort } = options;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function checkedLetPattern(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  let { sort } = options;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

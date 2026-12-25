// Each local is written again by one statement that is no plain `=`. Its first
// value stays a source, and so does an open value that is added. Every function
// is reported.
import { query } from '@example/db';

export function appended(options: { sort: string }) {
  let column = options.sort;
  column += ' DESC';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function appendedOpenText(options: { sort: string }) {
  let column = 'name, ';
  column += options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function orWritten(options: { sort: string }) {
  let column = options.sort;
  column ||= 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function nullishWritten(options: { sort?: string }) {
  let column = options.sort;
  column ??= 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function nullishFilledLater(options: { sort: string }) {
  let column: string | undefined;
  column ??= options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function incremented(options: { sort: any }) {
  let column = options.sort;
  column++;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function patternWritten(options: { sort: string }, flag: boolean) {
  let column = options.sort;
  if (flag) ({ column } = { column: 'name' });
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function arrayPatternWritten(options: { sort: string }, flag: boolean) {
  let column = options.sort;
  if (flag) [column] = ['name'];
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function loopWritten(options: { sort: string }) {
  let column = options.sort;
  for (column of ['name']) console.log(column);
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function patternLocalAppended(options: { sort: string }) {
  let { sort } = options;
  sort += ' DESC';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function envFilled() {
  let schema = process.env.SCHEMA;
  schema ||= 'public';
  return query(`SELECT id FROM ${schema}.users`);
}

// A function can run before the query, wherever it stands in the file.
export function writtenByLaterFunction() {
  let column = 'name';
  const show = () => query(`SELECT id FROM users ORDER BY ${column}`);
  const choose = (value: string) => {
    column = value;
  };
  return { show, choose };
}

export function appendedByLaterFunction() {
  let column = 'name';
  const show = () => query(`SELECT id FROM users ORDER BY ${column}`);
  const add = (value: string) => {
    column += value;
  };
  return { show, add };
}

import { sql } from '@example/db';

declare const id: string;
declare const table: string;
declare const suffix: string;
declare const count: number;
declare function getId(): string;
declare function run(input: string): string;
declare function html(strings: TemplateStringsArray, ...values: unknown[]): string;
declare function helper(input: string): string;

// Tagged SQL template + clean twin
const tagged = sql`SELECT id FROM users WHERE id = ${id}`;
const markup = html`<section>Select a plan</section>`;
const rawTag = String.raw`SELECT id FROM users`;

// Static and dynamic `+` concatenation + clean twin + outermost dedup
const split = 'SELECT id ' + 'FROM users';
const splitTemplate = 'SELECT id ' + `FROM users WHERE id = ${id}`;
const prefixed = 'note: ' + 'SELECT 1';
const multi = 'SELECT 1' + '; ' + 'SELECT 2';
const partial = 'SELECT id FROM users' + suffix;
const partialSemi = 'SELECT id FROM users; ' + suffix;
const trailingVar = 'DELETE FROM users WHERE id = ' + id;
const middleVar = 'DELETE FROM users WHERE id = ' + id + ' AND x = 1';
const callOperand = 'DELETE FROM users WHERE id = ' + getId();
const callInnerSql = 'x' + run('SELECT 1');
const nonStringSum = count + 1;

// Leading SQL comments + comment-only clean twin
const lineComment = '-- fetch active users\nSELECT id FROM users';
const blockComment = `/* fetch user */\nSELECT id FROM ${table} WHERE id = ${id}`;
const onlyComment = '-- just a comment';

// Hole inside non-SQL template still reports nested SQL literal
const wrapped = `failed: ${'SELECT 1'}`;

// Type-level string literal stays quiet; runtime TS wrapper reports once
type SqlLiteralType = 'SELECT 1';
const typed = ('SELECT 1') as const;
const propKey = { 'SELECT 1': 'not sql', [helper('plain')]: 'plain' };
const dynamicImport = () => import('./helper');
class SampleRepo {
  static query = 'SELECT 1';
}

// Code after an exit: finally and hoisted function
function afterExit(flag: boolean): string {
  try {
    if (flag) {
      return helper('plain text');
    }
    throw new Error('stop');
  } finally {
    helper('SELECT 1');
  }
  function hoisted() {
    return 'DELETE FROM items WHERE id = 1';
  }
}

export type { SqlLiteralType };
export {
  tagged,
  markup,
  rawTag,
  split,
  splitTemplate,
  prefixed,
  multi,
  partial,
  partialSemi,
  trailingVar,
  middleVar,
  callOperand,
  callInnerSql,
  nonStringSum,
  lineComment,
  blockComment,
  onlyComment,
  wrapped,
  typed,
  propKey,
  dynamicImport,
  SampleRepo,
  afterExit,
};

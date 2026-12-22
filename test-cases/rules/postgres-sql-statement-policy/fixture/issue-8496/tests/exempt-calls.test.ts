import assert from 'node:assert/strict';
import { parseSql, parseSql as parseAlias } from '@example/parser';
import * as parserNs from '@example/parser/v2';
import { parseSql as wrongParse } from '@other/parser';
import { expect as importedExpect } from 'vitest';

declare const id: string;
declare const captured: string;
declare const promise: Promise<string>;
declare const dynamicKey: 'toContain';
declare function helper(input: string): string;
declare class QueryBox {
  constructor(sql: string);
}
declare function expect(value: unknown): {
  toContain(expected: string): void;
  not: { toContain(expected: string): void };
  resolves: { toEqual(expected: unknown): Promise<void> };
  toBe(expected: unknown): void;
  notToThrow?: () => void;
};

// Exempt: global expect + fluent chains + globalThis + optional/computed member
expect(captured).toContain('SELECT id FROM users');
expect(captured).not.toContain('DELETE FROM users WHERE id = 1');
await expect(promise).resolves.toEqual({ sql: 'SELECT 1' });
globalThis.expect(captured).toContain('SELECT 1');
expect(captured)['toContain']('SELECT id FROM users');
expect(captured)?.toContain('SELECT id FROM users');
expect(captured)?.[`toContain`]('SELECT id FROM users');
expect(captured).toContain('DELETE FROM users WHERE id = ' + id);

// Exempt: imported calls (named, aliased, namespace subpath, default member, tagged)
importedExpect(captured).toContain('SELECT id FROM users');
parseSql('SELECT id FROM users');
parseAlias('SELECT id FROM users');
parserNs.parseSql('SELECT id FROM users');
assert.equal(captured, 'SELECT id FROM users');
parseSql`SELECT id FROM users`;

// NOT exempt: shadowed global, wrong module, non-exempt call/callback/new inside exempt call
function shadowed(expect: (v: unknown) => { toContain(s: string): void }) {
  expect(captured).toContain('SELECT id FROM users');
}
wrongParse('SELECT id FROM users');
expect(helper('DELETE FROM users WHERE id = 1')).toBe('ok');
expect(() => helper('UPDATE users SET name = 1')).toBe('ok');
expect(new QueryBox('SELECT id FROM users')).toBe('ok');
expect(captured).toContain('x' + helper('SELECT 1'));
expect(captured)[dynamicKey]('SELECT id FROM users');

export { shadowed };

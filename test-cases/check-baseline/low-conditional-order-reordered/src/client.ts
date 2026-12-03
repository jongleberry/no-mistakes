declare function pickA(): string;
declare function pickB(): string;

const b = pickB();
const a = pickA();
const nested = Math.random() > 0.5 ? a : 'SELECT id FROM users';

export function run(client: { query: (sql: string) => unknown }, cond: boolean) {
  return client.query(cond ? nested : b);
}

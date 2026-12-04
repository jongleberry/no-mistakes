declare function pickA(): string;
declare function pickB(): string;

const a = pickA();
const b = pickB();
const nested = Math.random() > 0.5 ? a : 'SELECT id FROM users';

export function run(client: { query: (sql: string) => unknown }, cond: boolean) {
  return client.query(cond ? nested : b);
}

import { execute } from '@example/db';

declare const external: { query(input: string | { text: string }): void };
declare const flag: boolean;

const text = flag ? 'SELECT id FROM users' : 'DELETE FROM archived_users';
external.query(text);
execute(text);

const first = 'SELECT id FROM orders';
const mixed = flag ? first : 'DELETE FROM orders';
external.query(mixed);

const duplicate = flag ? first : first;
external.query(duplicate);

const cycleA: string = cycleB;
const cycleB: string = cycleA;
external.query(cycleA);

declare const search: { query(value: unknown): void };
declare const flag: boolean;
declare function build(): unknown;

const term = flag ? 'by name' : 42;
search.query(term);
search.query(42);
search.query(flag ? true : null);
const other = flag ? (123n as const) : /pattern/;
search.query(other);
const disabled = false;
search.query(disabled);

const dynamic = flag ? 'by name' : build();
search.query(dynamic);
const unresolved = flag ? 42 : unknownName;
search.query(unresolved);
const statement = flag ? null : 'SELECT id FROM users';
search.query(statement);

search.query('SELECT id FROM orders'); search.query(42); // no-mistakes-unanalyzable: number only
// no-mistakes-unanalyzable: search term only
search.query(term); search.query('SELECT id FROM accounts');

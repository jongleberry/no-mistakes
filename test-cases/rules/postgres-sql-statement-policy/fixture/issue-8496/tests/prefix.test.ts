declare const prefix: string;
declare const id: number;
declare function query(text: string): void;
declare function expect(value: string): void;

query('BEGIN');
query('VACUUM ANALYZE records');
query(`${prefix} SELECT 1`);
query(`  ${prefix} /* trace */ SELECT * FROM records WHERE id = ${id}`);
query(String.raw`${prefix} SELECT 2`);
query(prefix + ' SELECT ' + '3');
query(`${prefix} Select a plan`);
query(`${prefix} FROM records`);
query(`${prefix}`);
expect(`${prefix} SELECT 4`);

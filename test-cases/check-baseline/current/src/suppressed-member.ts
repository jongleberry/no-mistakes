// no-mistakes-disable-file postgres-no-offset
// no-mistakes-disable-file postgres-require-query-annotation
declare const client: { query(sql: string): void };

// no-mistakes-unanalyzable: This query is sent to a separate database.
client.query('SELECT id FROM shipments');
client.query('SELECT id FROM orders');

declare const client: { query(sql: string): unknown };
client.query('SELECT id ' + 'FROM orders');

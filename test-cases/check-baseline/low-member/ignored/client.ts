declare const client: { query(input: string): void };

client.query('SELECT id FROM orders');

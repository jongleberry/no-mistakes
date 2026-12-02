declare const client: { query(input: string | { text: string }): void };

const sql = 'SELECT id FROM orders';
client.query(sql);
client.query('SELECT id FROM shipments');
client.query('orders by customer');
client.query({ text: 'SELECT id FROM returns' });

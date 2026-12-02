declare const client: { query(sql: string | { text: string }): void };

const changed = 'SELECT id FROM archived_orders';
client.query(changed);
const same = `SELECT   id
FROM refunds`;
client.query(same);
client.query({ text: 'SELECT   id FROM items' });
client.query({ text: 'SELECT id FROM shipments' });
client.query({ text: 'search by customer' });

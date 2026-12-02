declare const client: { query(sql: string | { text: string }): void };

const changed = 'SELECT id FROM orders';
client.query(changed);
const same = 'SELECT id FROM refunds';
client.query(same);
client.query({ text: 'SELECT id FROM items' });

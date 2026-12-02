declare const client: { query(sql: string): void };

const changed = 'SELECT id FROM archived_orders';
client.query(changed);
const same = `SELECT   id
FROM refunds`;
client.query(same);

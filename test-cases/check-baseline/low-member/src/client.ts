declare const client: { query(input: string | { text: string }): void };

const sql = 'SELECT id FROM orders';
client.query(sql);
client.query('SELECT id FROM shipments');
client.query('orders by customer');
client.query({ text: 'SELECT id FROM returns' });

const base = 'SELECT id FROM invoices';
const alias = (base as string);
const chained = alias;
client.query(chained);
client.query({ text: chained });

function queryShadow(base: string) {
  const shadowAlias = base;
  client.query(shadowAlias);
}

declare const flag: boolean;
client.query({ text: flag ? 'SELECT id FROM invoices' : 'SELECT id FROM refunds' });

client.query(flag ? 'SELECT id FROM invoices' : 'DELETE FROM refunds');
client.query(flag ? describeInvoices() : describeRefunds());

import SQL from "sql-template-strings";
const tagged = SQL`SELECT id FROM archived_orders`;
client.query(tagged);

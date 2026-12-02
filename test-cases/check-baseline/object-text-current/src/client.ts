declare const external: { query(input: { text: string }): void };
declare const flag: boolean;
declare const unknownSql: string;

const sql = 'SELECT id FROM archived_orders';
external.query({ text: sql });

const conditional = flag ? 'SELECT id FROM invoices' : 'DELETE FROM archived_invoices';
external.query({ text: conditional });

let composed = 'SELECT id FROM items';
if (flag) {
  composed += ' WHERE id = 1';
}
external.query({ text: composed });

external.query({ text: unknownSql });
external.query({ text: 'SELECT id FROM returns' });

declare const client: { query(sql: string): unknown };
declare const table: string;
declare const otherTable: string;

const text = `SELECT id FROM ${otherTable}`;
client.query(text);

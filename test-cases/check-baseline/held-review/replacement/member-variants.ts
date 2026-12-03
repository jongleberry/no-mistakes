import sql from 'sql-template-strings';
declare const client: { query(input: { text: unknown }): unknown };
declare const enabled: boolean;

const statement = sql`SELECT id FROM users`;
if (enabled) statement.append(" WHERE archived");
client.query({ text: statement });

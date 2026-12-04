export function run(client: { query: (sql: string) => unknown }) {
  return client.query('SELECT id FROM users');
}

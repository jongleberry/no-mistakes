import { execute } from './local';

export function loadUsers(db: { query: (sql: string | { text: string }) => unknown }) {
  execute('SELECT id FROM orders');
  db.query('SELECT name FROM users');
  db.query({ text: 'SELECT id FROM accounts' });
  return db.query('non-sql value');
}

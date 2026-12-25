import { query } from '@example/db';

export async function literalInLet() {
  let row = { name: 'public' };
  return query(`SELECT id FROM ${row.name}.users`);
}

export async function rowValueAsBind() {
  const result = await query('SELECT id FROM accounts');
  let row = result.rows[0];
  return query('SELECT id FROM public.users WHERE account = $1', [row.id]);
}

export async function checkedRowValue() {
  const result = await query('SELECT name FROM schemas');
  const row = result.rows[0] || { name: 'public' };
  const schema = ['public', 'archive'].includes(row.name) ? 'archive' : 'public';
  return query(`SELECT id FROM ${schema}.users`);
}

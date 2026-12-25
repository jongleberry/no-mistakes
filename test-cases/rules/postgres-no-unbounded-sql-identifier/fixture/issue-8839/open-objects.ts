import { query } from '@example/db';

export async function rowInLet() {
  const result = await query('SELECT name FROM schemas');
  let row = result.rows[0];
  return query(`SELECT id FROM ${row.name}.users`);
}

export async function rowWithFallback() {
  const result = await query('SELECT name FROM schemas');
  const row = result.rows[0] || { name: 'public' };
  return query(`SELECT id FROM ${row.name}.users`);
}

export async function rowsInLet() {
  const result = await query('SELECT name FROM schemas');
  let rows = result.rows;
  return query(`SELECT id FROM ${rows[0].name}.users`);
}

export function envInLet() {
  let env = process.env;
  return query(`SELECT id FROM ${env.SCHEMA}.users`);
}

export function envValueWithFallback() {
  const schema = process.env.SCHEMA || 'public';
  return query(`SELECT id FROM ${schema}.users`);
}

export function envValueInLet() {
  let schema = process.env.SCHEMA;
  return query(`SELECT id FROM ${schema}.users`);
}

export async function rowValueInLet() {
  const result = await query('SELECT name FROM schemas');
  let schema = result.rows[0].name || 'public';
  return query(`SELECT id FROM ${schema}.users`);
}

export function envWithFallback() {
  const env = process.env || {};
  return query(`SELECT id FROM ${env.SCHEMA}.users`);
}

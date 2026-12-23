import { query } from '@example/db';

export function constMember(options: { sort: string }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function ternaryMember(options: { sort: string }, flag: boolean) {
  const column = flag ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function nullishMember(options: { sort?: string }) {
  const column = options.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function letParameter(sort: string) {
  let column = sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function orMember(options: { sort?: string }) {
  const column = options.sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function orParameter(sort?: string) {
  const column = sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function nestedMember(req: { query: { sort: string } }) {
  const column = req.query.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function memberInTwoSteps(req: { query: { sort: string } }) {
  const parameters = req.query;
  const column = parameters.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function templateMember(options: { sort: string }) {
  const column = `${options.sort}_at`;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function concatenatedMember(options: { sort: string }) {
  const column = 'created_' + options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function copyOfCopy(options: { sort: string }) {
  const first = options.sort;
  const column = first;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export const arrow = (options: { sort: string }) => {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
};

export function letMember(options: { sort: string }) {
  let column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function letDestructured(options: { sort: string }) {
  let { sort } = options;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function letObject(options: { sort: string }) {
  let copy = options;
  return query(`SELECT id FROM users ORDER BY ${copy.sort}`);
}

const COLUMNS = ['name', 'created_at'];

export function unionTypedMember(options: { sort: 'name' | 'created_at' }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function innerCheckedOuterUsed(options: { sort: string }, flag: boolean) {
  let column = options.sort;
  if (flag) {
    let column = options.sort;
    if (!COLUMNS.includes(column)) throw new Error('bad column');
    console.log(column);
  }
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

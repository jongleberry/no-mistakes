import { query } from '@example/db';
import { IMPORTED } from './lists';

const SORTABLE = ['name', 'created_at'];
const SORT_SET = new Set(['name', 'created_at']);
const FROZEN = ['name', 'created_at'] as const;

export function ternary(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function setTernary(options: { sort: string }) {
  const column = SORT_SET.has(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function inTemplate(options: { sort: string }) {
  return query(
    `SELECT id FROM users ORDER BY ${SORTABLE.includes(options.sort) ? options.sort : 'name'}`,
  );
}

export function frozen(options: { sort: string }) {
  const column = FROZEN.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function imported(options: { sort: string }) {
  const column = IMPORTED.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function positiveIf(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
  return query('SELECT id FROM users ORDER BY name');
}

export function withoutBlock(options: { sort: string }) {
  if (SORT_SET.has(options.sort))
    return query(`SELECT id FROM users ORDER BY ${options.sort}`);
  return query('SELECT id FROM users ORDER BY name');
}

export function predicate(options: { sort: string }) {
  const sort = options.sort;
  if (SORTABLE.some((item) => item === sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function conjunction(options: { sort: string }, enabled: boolean, admin: boolean) {
  if (enabled && SORTABLE.includes(options.sort) && admin) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function negatedTernary(options: { sort: string }) {
  const column = !SORTABLE.includes(options.sort) ? 'name' : options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function negatedElse(options: { sort: string }, locked: boolean) {
  if (locked || !SORTABLE.includes(options.sort)) {
    return query('SELECT id FROM users ORDER BY name');
  } else {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function elseIf(options: { sort: string }, locked: boolean) {
  if (locked) {
    return query('SELECT id FROM users ORDER BY name');
  } else if (SORTABLE.includes(options.sort)) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export const arrow = (options: { sort: string }) => {
  const column = SORTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
};

export function elseThrows(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    query('SELECT 1');
  } else {
    throw new Error('bad sort');
  }
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function returnElse(options: { sort: string }) {
  if (!SORTABLE.includes(options.sort)) {
    return null;
  } else {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
  }
  const column = options.sort;
  return query(`SELECT id FROM accounts ORDER BY ${column}`);
}

export function throwInTry(options: { sort: string }) {
  try {
    if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  } catch {
    return null;
  }
}

export function throwInLoop(options: { sort: string }, ids: string[]) {
  for (const id of ids) {
    if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function branchInLoop(options: { sort: string }, ids: string[]) {
  for (const id of ids) {
    if (SORTABLE.includes(options.sort)) {
      const column = options.sort;
      query(`SELECT id FROM users ORDER BY ${column}`);
    }
  }
}

export function branchInTry(options: { sort: string }) {
  try {
    const column = SORT_SET.has(options.sort) ? options.sort : 'name';
    return query(`SELECT id FROM users ORDER BY ${column}`);
  } finally {
    query('SELECT 1');
  }
}

export function throwInSwitch(options: { sort: string }, kind: string) {
  switch (kind) {
    case 'users': {
      if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
      const column = options.sort;
      return query(`SELECT id FROM users ORDER BY ${column}`);
    }
    default:
      return null;
  }
}

export function nestedTernary(options: { sort: string; other: string }) {
  const column = SORTABLE.includes(options.sort)
    ? options.sort
    : SORT_SET.has(options.other)
      ? options.other
      : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function templateArm(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort) ? `${options.sort}` : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function exitWithoutSemicolon(options: { sort: string }) {
  if (!SORTABLE.includes(options.sort)) throw new Error('unknown sort')
  const column = options.sort
  return query(`SELECT id FROM users ORDER BY ${column}`)
}

export function innerVariableInLoop(options: { sort: string }, ids: string[]) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  for (const id of ids) {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
    {
      let column = 'name';
      column = id;
    }
  }
}

export function assignedInBranch(options: { sort: string }) {
  let column = 'name';
  if (SORTABLE.includes(options.sort)) column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function assignedInBothBranches(options: { sort: string }) {
  let column;
  if (SORTABLE.includes(options.sort)) column = options.sort;
  else column = 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function parameterAssignedInBranch(sort: string) {
  let column = 'name';
  if (SORTABLE.includes(sort)) column = sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function parameterAssignedInBothBranches(sort: string) {
  let column;
  if (SORTABLE.includes(sort)) column = sort;
  else column = 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function checkedAfterFallback(options: { sort?: string }) {
  let column = options.sort;
  if (column === undefined) column = 'name';
  if (!SORTABLE.includes(column)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function assignedInClosure(options: { sort: string }) {
  let column = 'name';
  const choose = () => {
    column = SORTABLE.includes(options.sort) ? options.sort : 'created_at';
  };
  choose();
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function copiedBetweenWrites(options: { sort: string }, ids: string[]) {
  let column = 'name';
  for (const id of ids) {
    const previous = column;
    column = SORTABLE.includes(options.sort) ? options.sort : previous;
    query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

import { query } from '@example/db';
import { IMPORTED } from './lists';

const SORTABLE = ['name', 'created_at'];
const SORT_SET = new Set(['name', 'created_at']);
const FROZEN = ['name', 'created_at'] as const;

export function ternary(sort: string) {
  const column = SORTABLE.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function setTernary(sort: string) {
  const column = SORT_SET.has(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function inTemplate(sort: string) {
  return query(`SELECT id FROM users ORDER BY ${SORTABLE.includes(sort) ? sort : 'name'}`);
}

export function frozen(sort: string) {
  const column = FROZEN.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function imported(sort: string) {
  const column = IMPORTED.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function positiveIf(sort: string) {
  if (SORTABLE.includes(sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  return query('SELECT id FROM users ORDER BY name');
}

export function withoutBlock(sort: string) {
  if (SORT_SET.has(sort)) return query(`SELECT id FROM users ORDER BY ${sort}`);
  return query('SELECT id FROM users ORDER BY name');
}

export function predicate(sort: string) {
  if (SORTABLE.some((item) => item === sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function conjunction(sort: string, enabled: boolean, admin: boolean) {
  if (enabled && (SORTABLE.includes(sort) && admin)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function negatedTernary(sort: string) {
  const column = !SORTABLE.includes(sort) ? 'name' : sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function negatedElse(sort: string, locked: boolean) {
  if (locked || !SORTABLE.includes(sort)) {
    return query('SELECT id FROM users ORDER BY name');
  } else {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function elseIf(sort: string, locked: boolean) {
  if (locked) {
    return query('SELECT id FROM users ORDER BY name');
  } else if (SORTABLE.includes(sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export const arrow = (sort: string) =>
  SORTABLE.includes(sort)
    ? query(`SELECT id FROM users ORDER BY ${sort}`)
    : query('SELECT id FROM users ORDER BY name');

export function member(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    return query(`SELECT id FROM users ORDER BY ${options.sort}`);
  }
}

export const arrowInTemplate = (sort: string) =>
  query(`SELECT id FROM users ORDER BY ${SORT_SET.has(sort) ? sort : 'name'}`);

export function elseThrows(sort: string) {
  if (SORTABLE.includes(sort)) {
    query('SELECT 1');
  } else {
    throw new Error('bad sort');
  }
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function returnElse(sort: string) {
  if (!SORTABLE.includes(sort)) {
    return null;
  } else {
    query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  return query(`SELECT id FROM accounts ORDER BY ${sort}`);
}

export function throwInTry(sort: string) {
  try {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  } catch {
    return null;
  }
}

export function throwInLoop(sort: string, ids: string[]) {
  for (const id of ids) {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function branchInLoop(sort: string, ids: string[]) {
  for (const id of ids) {
    if (SORTABLE.includes(sort)) query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function branchInTry(sort: string) {
  try {
    return SORT_SET.has(sort) ? query(`SELECT id FROM users ORDER BY ${sort}`) : null;
  } finally {
    query('SELECT 1');
  }
}

export function throwInSwitch(sort: string, kind: string) {
  switch (kind) {
    case 'users':
      if (!SORTABLE.includes(sort)) throw new Error('bad sort');
      return query(`SELECT id FROM users ORDER BY ${sort}`);
    default:
      return null;
  }
}

export function nestedTernary(sort: string, other: string) {
  const column = SORTABLE.includes(sort) ? sort : SORT_SET.has(other) ? other : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function templateArm(sort: string) {
  const column = SORTABLE.includes(sort) ? `${sort}` : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function exitWithoutSemicolon(sort: string) {
  if (!SORTABLE.includes(sort)) throw new Error('unknown sort')
  return query(`SELECT id FROM users ORDER BY ${sort}`)
}

export function checkedEveryIteration(sort: string, ids: string[], other: string) {
  for (const id of ids) {
    if (SORTABLE.includes(sort)) query(`SELECT id FROM users ORDER BY ${sort}`);
    sort = other;
  }
}

export function thrownEveryIteration(sort: string, ids: string[], other: string) {
  while (ids.length) {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    query(`SELECT id FROM users ORDER BY ${sort}`);
    sort = other;
  }
}

export function innerVariableInLoop(sort: string, ids: string[]) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  for (const id of ids) {
    query(`SELECT id FROM users ORDER BY ${sort}`);
    {
      let sort = 'name';
      sort = id;
    }
  }
}

export function writtenAfterLoop(sort: string, ids: string[], other: string) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  for (const id of ids) {
    query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  sort = other;
}

export function laterClosureWrites(sort: string) {
  const read = () => {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function earlierClosureWrites(sort: string) {
  const set = (value: string) => {
    sort = value;
  };
  const read = () => {
    if (SORTABLE.includes(sort)) return query(`SELECT id FROM users ORDER BY ${sort}`);
    return SORT_SET.has(sort) ? query(`SELECT id FROM users ORDER BY ${sort}`) : undefined;
  };
  return { read, set };
}

export function copiedBeforeAwait(sort: string, ready: Promise<void>) {
  const read = async () => {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    const column = sort;
    await ready;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function checkedInLoopWithSetter(sort: string, ids: string[]) {
  const read = () => {
    for (const id of ids) {
      if (!SORTABLE.includes(sort)) throw new Error(id);
      query(`SELECT id FROM users ORDER BY ${sort}`);
    }
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function returnedClosureWrites(sort: string, other: string) {
  if (SORTABLE.includes(sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  return () => {
    sort = other;
  };
}

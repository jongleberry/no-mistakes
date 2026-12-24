import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'];
let MUTABLE = ['name', 'created_at'];
const PUSHED = ['name', 'created_at'];
const OPEN = loadColumns();

export function extend(column: string) {
  PUSHED.push(column);
}

export function wrongBranch(sort: string) {
  const column = SORTABLE.includes(sort) ? 'name' : sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function afterIf(sort: string) {
  if (SORTABLE.includes(sort)) {
    query('SELECT 1');
  }
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function inElse(sort: string) {
  if (SORTABLE.includes(sort)) {
    return query('SELECT 1');
  } else {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function disjunction(sort: string, trusted: boolean) {
  if (SORTABLE.includes(sort) || trusted) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function negatedConjunction(sort: string, locked: boolean) {
  if (locked && !SORTABLE.includes(sort)) {
    return query('SELECT 1');
  } else {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function mutableList(sort: string) {
  const column = MUTABLE.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function pushedList(sort: string) {
  const column = PUSHED.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function openList(sort: string) {
  const column = OPEN.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function reassigned(sort: string, other: string) {
  if (SORTABLE.includes(sort)) {
    sort = other;
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function reassignedAtBranchStart(sort: string, other: string) {
  if (SORTABLE.includes(sort)) sort = other, query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function reassignedInClosure(sort: string, other: string, run: () => void) {
  if (SORTABLE.includes(sort)) {
    return run(), query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  return () => {
    sort = other;
  };
}

export function otherVariable(sort: string, other: string) {
  const column = SORTABLE.includes(other) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function shadowed(sort: string, other: string) {
  if (SORTABLE.includes(sort)) {
    const sort = other;
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function callbackInBranch(sort: string) {
  if (SORTABLE.includes(sort)) {
    return [1].map(() => query(`SELECT id FROM users ORDER BY ${sort}`));
  }
}

export function callbackAfterThrow(sort: string) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  return [1].map(() => query(`SELECT id FROM users ORDER BY ${sort}`));
}

export function writtenInTest(sort: string, other: string) {
  if (SORTABLE.includes(sort) && (sort = other)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function writtenByHoistedFunction(sort: string, other: string) {
  if (SORTABLE.includes(sort)) {
    replace();
    return query(`SELECT id FROM users ORDER BY ${sort}`);
    function replace() {
      sort = other;
    }
  }
}

export function afterTry(sort: string) {
  try {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  } catch {
    query('SELECT 1');
  }
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function positiveThrow(sort: string) {
  if (SORTABLE.includes(sort)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function lowered(sort: string) {
  const column = SORTABLE.includes(sort.toLowerCase()) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// The shadowed-list case is in shadowed.ts. A parameter that reuses a list's
// name makes every proof by that list fail in its file, so here it would hide
// whether the other cases are reported for their own reason.
//

export function defaulted(sort: string) {
  if (!SORTABLE.includes(sort)) sort = 'name';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function reassignedByTernary(sort: string) {
  sort = SORTABLE.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function writtenLaterInForOf(sort: string, ids: string[], other: string) {
  if (SORTABLE.includes(sort)) {
    for (const id of ids) {
      query(`SELECT id FROM users ORDER BY ${sort}`);
      sort = other;
    }
  }
}

export function writtenLaterAfterThrow(sort: string, ids: string[], other: string) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  for (const id of ids) {
    query(`SELECT id FROM users ORDER BY ${sort}`);
    sort = other;
  }
}

export function writtenLaterInWhile(sort: string, ids: string[]) {
  if (SORTABLE.includes(sort)) {
    while (ids.length) {
      query(`SELECT id FROM users ORDER BY ${sort}`);
      sort = ids.pop();
    }
  }
}

export function writtenInForHeader(sort: string, ids: string[]) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  for (let i = 0; i < ids.length; sort = ids[i++]) {
    query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function appendedInForIn(sort: string, ids: string[]) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  for (const key in ids) {
    query(`SELECT id FROM users ORDER BY ${sort}`);
    sort += key;
  }
}

export function destructuredInDoWhile(sort: string, ids: string[]) {
  if (!SORTABLE.includes(sort)) throw new Error('bad sort');
  do {
    query(`SELECT id FROM users ORDER BY ${sort}`);
    [sort] = ids;
  } while (ids.length);
}

export function awaitedBeforeQuery(sort: string, ready: Promise<void>) {
  const read = async () => {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    await ready;
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function setterCalledBeforeQuery(sort: string, next: string) {
  const read = () => {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    set(next);
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  };
  const set = (value: string) => {
    sort = value;
  };
  return read;
}

export function awaitedInTest(sort: string, allowed: () => Promise<boolean>) {
  const read = async () => {
    if (SORTABLE.includes(sort) && (await allowed())) {
      return query(`SELECT id FROM users ORDER BY ${sort}`);
    }
    return undefined;
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function queriedAgainInLoop(sort: string, ids: string[]) {
  const read = async () => {
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    for (const id of ids) {
      await query(`SELECT id FROM users ORDER BY ${sort}`, [id]);
    }
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

export function drainedBeforeQuery(sort: string, stream: AsyncIterable<string>) {
  const read = async () => {
    const seen: string[] = [];
    if (!SORTABLE.includes(sort)) throw new Error('bad sort');
    for await (seen[0] of stream) {
    }
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  };
  const set = (value: string) => {
    sort = value;
  };
  return { read, set };
}

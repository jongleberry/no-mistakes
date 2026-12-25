import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'];
let MUTABLE = ['name', 'created_at'];
const PUSHED = ['name', 'created_at'];
const OPEN = loadColumns();

export function extend(column: string) {
  PUSHED.push(column);
}

export function wrongBranch(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort) ? 'name' : options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function afterIf(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    query('SELECT 1');
  }
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function inElse(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    return query('SELECT 1');
  } else {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function disjunction(options: { sort: string }, trusted: boolean) {
  if (SORTABLE.includes(options.sort) || trusted) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function negatedConjunction(options: { sort: string }, locked: boolean) {
  if (locked && !SORTABLE.includes(options.sort)) {
    return query('SELECT 1');
  } else {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function mutableList(options: { sort: string }) {
  const column = MUTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function pushedList(options: { sort: string }) {
  const column = PUSHED.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function openList(options: { sort: string }) {
  const column = OPEN.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function reassigned(options: { sort: string }, other: string) {
  if (SORTABLE.includes(options.sort)) {
    options.sort = other;
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function reassignedAtBranchStart(options: { sort: string }, other: string) {
  if (SORTABLE.includes(options.sort))
    options.sort = other, query(`SELECT id FROM users ORDER BY ${options.sort}`);
}

export function reassignedInClosure(options: { sort: string }, other: string) {
  if (SORTABLE.includes(options.sort)) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
  return () => {
    options.sort = other;
  };
}

export function otherVariable(options: { sort: string; other: string }) {
  const column = SORTABLE.includes(options.other) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function shadowed(options: { sort: string }, other: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    const options = other;
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function callbackInBranch(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) {
    return [1].map(() => {
      const column = options.sort;
      return query(`SELECT id FROM users ORDER BY ${column}`);
    });
  }
}

export function callbackAfterThrow(options: { sort: string }) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  return [1].map(() => {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  });
}

export function writtenInTest(options: { sort: string }, other: string) {
  if (SORTABLE.includes(options.sort) && (options.sort = other)) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function writtenByHoistedFunction(options: { sort: string }, other: string) {
  if (SORTABLE.includes(options.sort)) {
    replace();
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
    function replace() {
      options.sort = other;
    }
  }
}

export function afterTry(options: { sort: string }) {
  try {
    if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  } catch {
    query('SELECT 1');
  }
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function positiveThrow(options: { sort: string }) {
  if (SORTABLE.includes(options.sort)) throw new Error('bad sort');
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function lowered(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort.toLowerCase()) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function reassignedByTernary(options: { sort: string }) {
  let column = options.sort;
  column = SORTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function writtenLaterInForOf(options: { sort: string }, ids: string[], other: string) {
  if (SORTABLE.includes(options.sort)) {
    for (const id of ids) {
      const column = options.sort;
      query(`SELECT id FROM users ORDER BY ${column}`);
      options.sort = other;
    }
  }
}

export function writtenLaterAfterThrow(options: { sort: string }, ids: string[], other: string) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  for (const id of ids) {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
    options.sort = other;
  }
}

export function writtenLaterInWhile(options: { sort: string }, ids: string[]) {
  if (SORTABLE.includes(options.sort)) {
    while (ids.length) {
      const column = options.sort;
      query(`SELECT id FROM users ORDER BY ${column}`);
      options.sort = ids.pop();
    }
  }
}

export function writtenInForHeader(options: { sort: string }, ids: string[]) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  for (let i = 0; i < ids.length; options.sort = ids[i++]) {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function appendedInForIn(options: { sort: string }, ids: string[]) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  for (const key in ids) {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
    options.sort += key;
  }
}

export function destructuredInDoWhile(options: { sort: string }, ids: string[]) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  do {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
    [options.sort] = ids;
  } while (ids.length);
}

// A check after the copy that replaces it does not clear the initializer.
export function replacedMember(options: { sort: string }) {
  let column = options.sort;
  if (!SORTABLE.includes(column)) column = 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function replacedParameter(sort: string) {
  let column = sort;
  if (!SORTABLE.includes(column)) column = 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// Each has one write that is checked and one that records no value, so the
// local is not proven.
export function appended(options: { sort: string; suffix: string }) {
  let column = 'name';
  if (SORTABLE.includes(options.sort)) column = options.sort;
  column += options.suffix;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function destructuredAssignment(options: { sort: string; rest: string[] }) {
  let column = 'name';
  if (SORTABLE.includes(options.sort)) column = options.sort;
  [column] = options.rest;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function loopVariable(options: { sort: string; sorts: string[] }) {
  let column = 'name';
  if (SORTABLE.includes(options.sort)) column = options.sort;
  for (column of options.sorts) {
    query('SELECT 1');
  }
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function oneUncheckedWrite(options: { sort: string; other: string }) {
  let column = 'name';
  if (SORTABLE.includes(options.sort)) column = options.sort;
  else column = options.other;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function writtenInClosure(options: { sort: string }) {
  let column = 'name';
  const choose = () => {
    column = options.sort;
  };
  choose();
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function writtenAfterCheck(options: { sort: string }) {
  let column = 'name';
  if (!SORTABLE.includes(column)) throw new Error('bad sort');
  column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// A local of a sibling block that is written again is another local.
export function siblingBlocks(options: { sort: string }, flag: boolean) {
  if (flag) {
    let column = 'name';
    column = 'created_at';
    return query(`SELECT id FROM users ORDER BY ${column}`);
  } else {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

export function siblingBlocksReversed(options: { sort: string }, flag: boolean) {
  if (flag) {
    const column = options.sort;
    return query(`SELECT id FROM users ORDER BY ${column}`);
  } else {
    let column = 'name';
    column = 'created_at';
    return query(`SELECT id FROM users ORDER BY ${column}`);
  }
}

// The cases below are correct code. A member that any statement of the function
// writes keeps no check, as with a direct `${options.sort}`.
export function checkedEveryIteration(
  options: { sort: string },
  ids: string[],
  other: string,
) {
  for (const id of ids) {
    if (SORTABLE.includes(options.sort)) {
      const column = options.sort;
      query(`SELECT id FROM users ORDER BY ${column}`);
    }
    options.sort = other;
  }
}

export function thrownEveryIteration(
  options: { sort: string },
  ids: string[],
  other: string,
) {
  while (ids.length) {
    if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
    options.sort = other;
  }
}

export function writtenAfterLoop(options: { sort: string }, ids: string[], other: string) {
  if (!SORTABLE.includes(options.sort)) throw new Error('bad sort');
  for (const id of ids) {
    const column = options.sort;
    query(`SELECT id FROM users ORDER BY ${column}`);
  }
  options.sort = other;
}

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

export function widenedUnionMember(options: { sort: 'name' | string }) {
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

// A value outside an identifier position is a bind value only when every part
// of it is a literal or comes from a plain parameter.
const USERS = 'users';

export function envLimit() {
  const limit = process.env.LIMIT;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function envFallbackLimit(options: { limit?: string }) {
  const limit = options.limit ?? process.env.LIMIT;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function rewrittenEnvLimit(options: { limit: string }) {
  let limit = options.limit;
  if (!limit) limit = process.env.LIMIT;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function loadedLimit() {
  const limit = loadLimit();
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

// A callback over an open collection gets open elements.
export function openElements(tables: { name: string }[]) {
  return tables.map((table) => {
    const name = table.name;
    return query(`SELECT count(*) FROM ${name}`);
  });
}

export function openMemberElements(options: { tables: { name: string }[] }) {
  options.tables.forEach((table) => {
    const { name } = table;
    query(`SELECT count(*) FROM ${name}`);
  });
}

export function route(app: any) {
  app.get('/users', (req: any) => {
    const sort = req.query.sort;
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  });
}

// A member type that does not close the value.
interface Open {
  sort: string;
}
interface Twice {
  sort: 'name';
}
interface Twice {
  other: number;
}
interface Base {
  sort: 'name';
}
interface Inherited extends Base {
  other: number;
}
interface Generic<T> {
  sort: T;
}

export function openInterfaceMember(options: Open) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function twiceDeclaredMember(options: Twice) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function inheritedMember(options: Inherited) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function genericMember(options: Generic<string>) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function writtenTypedMember(options: { sort: 'name' }, input: string) {
  options.sort = input;
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// A destructured parameter is proven only by a check of it that still holds.
export function checkedOtherName({ sort, other }: { sort: string; other: string }) {
  if (!COLUMNS.includes(other)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function checkedAfterUse({ sort }: { sort: string }) {
  query(`SELECT id FROM users ORDER BY ${sort}`);
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
}

export function writtenAfterPatternCheck({ sort }: { sort: string }, input: string) {
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  sort = input;
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

// Without `as const` the elements of a list are any string.
export function widenedElementMember(options: { sort: (typeof COLUMNS)[number] }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// An open member of an imported interface stays open; an inherited closed
// member (`extends`) is read from its base interface.
import type { Extended, One } from './shapes';
import type { Barrelled } from './barrel';

export function importedOpenMember(options: One) {
  const column = options.label;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function importedInheritedMember(options: Extended) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function barrelOpenMember(options: Barrelled) {
  const column = options.label;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// The accumulator of `reduce` starts from the initial value.
const STEPS = [{ name: 'users' }];

export function reducedFromInput(input: { name: string }) {
  return STEPS.reduce((total, step) => {
    const name = total.name;
    query(`SELECT count(*) FROM ${name}`);
    return total;
  }, input);
}

export function patternOpenMember({ filter }: { filter: { order: string } }) {
  const openOrder = filter.order;
  return query(`SELECT id FROM users ORDER BY ${openOrder}`);
}

import type DefaultOpen from './default-open';
export function separateDefaultOpenMember(options: DefaultOpen) {
  const openDefault = options.sort;
  return query(`SELECT id FROM users ORDER BY ${openDefault}`);
}

export function nullableText(options: { sort: string | null }) {
  const textSort = options.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${textSort}`);
}

export function nullableMixed(options: { sort: 'name' | string | undefined }) {
  const mixedSort = options.sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${mixedSort}`);
}

export function nullableOpenObject(options: { page: { sort: string } | null }) {
  const openSort = options.page!.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${openSort}`);
}

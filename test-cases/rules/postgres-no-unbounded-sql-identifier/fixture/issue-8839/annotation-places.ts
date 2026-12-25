import { query } from '@example/db';
import type {
  ForAlias,
  ForInterfaceMember,
  ForLeaf,
  ForNullable,
  ForParameter,
  ForParameterMember,
  ForPattern,
  ForPatternArrow,
  ForPatternDefault,
  ForPatternMember,
  ForPatternMethod,
  ForPatternNested,
  ForPatternRename,
} from './annotation-types';

// Each place an annotation can stand, with a local and with an imported type.
type LocalDirection = 'asc' | 'desc';
interface LocalInput {
  filter: { order: LocalDirection };
}
interface LocalOptions {
  order: LocalDirection;
}
interface ImportedMember {
  order: ForInterfaceMember;
}
type LocalAlias = LocalOptions;
type ImportedAlias = ForAlias;

export function parameterLocal(options: LocalOptions) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function parameterImported(options: ForParameter) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function parameterMemberLocal(options: { order: LocalDirection }) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function parameterMemberImported(options: { order: ForParameterMember }) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternLocal({ filter }: LocalInput) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternImported({ filter }: ForPattern) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternMemberLocal({ filter }: { filter: { order: LocalDirection } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternMemberImported({ filter }: { filter: { order: ForPatternMember } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternRenameLocal({ filter: chosen }: LocalInput) {
  const order = chosen.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternRenameImported({ filter: chosen }: ForPatternRename) {
  const order = chosen.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternNestedLocal({ outer: { filter } }: { outer: LocalInput }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternNestedImported({ outer: { filter } }: ForPatternNested) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternDefaultLocal({ filter }: LocalInput = { filter: { order: 'asc' } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function patternDefaultImported({
  filter,
}: ForPatternDefault = { filter: { order: 'asc' } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export const patternArrowLocal = ({ filter }: LocalInput) => {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
};

export const patternArrowImported = ({ filter }: ForPatternArrow) => {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
};

export class Methods {
  patternMethodLocal({ filter }: LocalInput) {
    const order = filter.order;
    return query(`SELECT id FROM users ORDER BY ${order}`);
  }

  patternMethodImported({ filter }: ForPatternMethod) {
    const order = filter.order;
    return query(`SELECT id FROM users ORDER BY ${order}`);
  }
}

export function interfaceMemberImported(options: ImportedMember) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function aliasLocal(options: LocalAlias) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function aliasImported(options: ImportedAlias) {
  const order = options.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function nullableLocal(options: LocalOptions | null) {
  const order = options!.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function nullableImported(options: ForNullable | null) {
  const order = options!.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function throughTwoFiles({ filter }: ForLeaf) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

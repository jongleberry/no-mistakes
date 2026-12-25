import type { LeafDirection } from './annotation-leaf';

// Every type here is imported for one place of annotation-places.ts only, so
// that no other annotation makes its import known.
export interface ForParameter {
  order: 'asc' | 'desc';
}
export type ForParameterMember = 'asc' | 'desc';
export interface ForPattern {
  filter: { order: 'asc' | 'desc' };
}
export type ForPatternMember = 'asc' | 'desc';
export interface ForPatternDefault {
  filter: { order: 'asc' | 'desc' };
}
export interface ForPatternRename {
  filter: { order: 'asc' | 'desc' };
}
export interface ForPatternNested {
  outer: { filter: { order: 'asc' | 'desc' } };
}
export interface ForPatternArrow {
  filter: { order: 'asc' | 'desc' };
}
export interface ForPatternMethod {
  filter: { order: 'asc' | 'desc' };
}
export type ForInterfaceMember = 'asc' | 'desc';
export type ForAlias = { order: 'asc' | 'desc' };
export type ForNullable = { order: 'asc' | 'desc' };
export interface ForLeaf {
  filter: { order: LeafDirection };
}

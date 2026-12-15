import { write } from './db.mjs';
import { makeAlwaysCallback, makeCallback } from './factory.mjs';
import { pages } from './pages.mjs';

type Execute = (cursor: number) => Promise<{ id: number }[]>;

function load(execute: Execute) {
  return pages(execute);
}

export function noop() {
  return load(async () => []);
}

function fallback(page = load(write)) {
  return page;
}

export function chooseUnknownOverride(ids: number[], override?: () => Promise<void>) {
  const fetch = override ?? fallback;
  for (const id of ids) fetch();
}

function boundSuppliedTarget(page = load(write)) {
  return page;
}

export function chooseOverrideOrBoundSupplied(ids: number[], override?: () => Promise<void>) {
  const bound = boundSuppliedTarget.bind(null, Promise.resolve());
  const fetch = override ?? bound;
  for (const id of ids) fetch();
}

function boundSuppliedExplicitTarget(page = load(write)) {
  return page;
}

export function chooseOverrideOrBoundSuppliedExplicitUndefined(
  ids: number[],
  override?: (page?: Promise<void>) => Promise<void>,
) {
  const bound = boundSuppliedExplicitTarget.bind(null, Promise.resolve());
  const fetch = override ?? bound;
  for (const id of ids) fetch(undefined);
}

function boundUndefinedTarget(page = load(write)) {
  return page;
}

export function chooseOverrideOrBoundUndefinedSuppliedCall(
  ids: number[],
  override?: (page?: Promise<void>) => Promise<void>,
) {
  const bound = boundUndefinedTarget.bind(null, undefined);
  const fetch = override ?? bound;
  for (const id of ids) fetch(Promise.resolve());
}

function nestedBoundTarget(page = load(write)) {
  return page;
}

function unreachableFallback(page = load(write)) {
  return page;
}

export function nestedCoalesceUnreachableFallback(
  ids: number[],
  override?: () => Promise<void>,
) {
  const bound = nestedBoundTarget.bind(null, Promise.resolve());
  const fetch = (override ?? bound) ?? unreachableFallback;
  for (const id of ids) fetch();
}

function chainedFallback(page = load(write)) {
  return page;
}

export function chainedUnknownOverridesFallback(
  ids: number[],
  primary?: () => Promise<void>,
  secondary?: () => Promise<void>,
) {
  const fetch = (primary ?? secondary) ?? chainedFallback;
  for (const id of ids) fetch();
}

export function forOfDistinctDefaultSlots(ids: number[]) {
  const preset = Promise.resolve();
  const entries = [
    { run: (page = load(write)) => page },
    { run: (_supplied: Promise<void>, page = load(write)) => page },
  ];
  for (const id of ids) {
    for (const entry of entries) entry.run(preset);
  }
}

function nullableFactoryFallback(page = load(write)) {
  return page;
}

export function chooseNullableFactoryFallback(
  ids: number[],
  flag: boolean,
  override?: () => Promise<void>,
) {
  const fetch = (override ?? makeCallback(flag)) ?? nullableFactoryFallback;
  for (const id of ids) fetch();
}

function nonNullFactoryUnreachable(page = load(write)) {
  return page;
}

export function chooseNonNullFactoryUnreachable(
  ids: number[],
  override?: () => Promise<void>,
) {
  const fetch = (override ?? makeAlwaysCallback()) ?? nonNullFactoryUnreachable;
  for (const id of ids) fetch();
}

function singleOmitted(page = load(write)) {
  return page;
}

function singleSupplied(page = load(write)) {
  return page;
}

function singleExplicitUndefined(page = load(write)) {
  return page;
}

function singleBoundSupplied(page = load(write)) {
  return page;
}

export function singleControls(ids: number[]) {
  const bound = singleBoundSupplied.bind(null, Promise.resolve());
  for (const id of ids) {
    singleOmitted();
    singleSupplied(Promise.resolve());
    singleExplicitUndefined(undefined);
    bound();
  }
}

function emptyOptionsFallback({ page = load(write) }: { page?: Promise<void> }) {
  return page;
}

export function fallbackEmptyOptions(
  ids: number[],
  override?: (input: { page?: Promise<void> }) => Promise<void>,
  options?: { page?: Promise<void> },
) {
  const fetch = override ?? emptyOptionsFallback;
  for (const id of ids) fetch(options ?? {});
}

function nestedChoiceFallback(
  { opts: { page = load(write) } = {} }: { opts?: { page?: Promise<void> } },
) {
  return page;
}

export function fallbackNestedChoice(
  ids: number[],
  override?: (input: { opts?: { page?: Promise<void> } }) => Promise<void>,
  opts?: { page?: Promise<void> },
) {
  const fetch = override ?? nestedChoiceFallback;
  for (const id of ids) fetch({ opts: opts ?? undefined });
}

function suppliedOptionsControl({ page = load(write) }: { page?: Promise<void> }) {
  return page;
}

export function fallbackSuppliedOptionsControl(
  ids: number[],
  override?: (input: { page?: Promise<void> }) => Promise<void>,
  options?: { page?: Promise<void> },
) {
  const fetch = override ?? suppliedOptionsControl;
  for (const id of ids) fetch(options ?? { page: Promise.resolve() });
}

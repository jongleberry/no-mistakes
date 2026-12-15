import { write } from './db.mjs';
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

function fallbackTwo(page = load(write)) {
  return page;
}

export function chooseBoundSuppliedAndFallback(
  ids: number[],
  override?: () => Promise<void>,
) {
  const bound = boundSuppliedTarget.bind(null, Promise.resolve());
  const fetch = (override ?? bound) ?? fallbackTwo;
  for (const id of ids) fetch();
}

function boundSuppliedExplicitTarget(page = load(write)) {
  return page;
}

function fallbackExplicit(page = load(write)) {
  return page;
}

export function chooseExplicitUndefined(
  ids: number[],
  override?: (page?: Promise<void>) => Promise<void>,
) {
  const bound = boundSuppliedExplicitTarget.bind(null, Promise.resolve());
  const fetch = (override ?? bound) ?? fallbackExplicit;
  for (const id of ids) fetch(undefined);
}

function boundUndefinedTarget(page = load(write)) {
  return page;
}

function fallbackSupplied(page = load(write)) {
  return page;
}

export function chooseBoundUndefinedAndSuppliedFallback(
  ids: number[],
  override?: (page?: Promise<void>) => Promise<void>,
) {
  const bound = boundUndefinedTarget.bind(null, undefined);
  const fetch = (override ?? bound) ?? fallbackSupplied;
  for (const id of ids) fetch(Promise.resolve());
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

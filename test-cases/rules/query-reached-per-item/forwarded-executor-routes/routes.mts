import { write } from './db.mjs';
import { pages } from './pages.mjs';

type Execute = (cursor: number) => Promise<{ id: number }[]>;

function load(execute: Execute) {
  return pages(execute);
}

export async function callerLoop(ids: number[]) {
  for (const id of ids) await load(write);
}

async function forwardLoop(execute: Execute, ids: number[]) {
  for (const id of ids) await load(execute);
}

export function run(ids: number[]) {
  return forwardLoop(write, ids);
}

export async function direct() {
  await load(write);
  // no-mistakes-disable-next-line query-reached-per-item: caller owns this page walk
  await load(write);
}

async function both(a: Execute, b: Execute, ids: number[]) {
  for (const id of ids) {
    await a(id);
    await b(id);
  }
}

async function twoLoops(execute: Execute, ids: number[]) {
  for (const id of ids) await execute(id);
  for (const id of ids) await execute(id);
}

export async function independent(select: () => Execute, ids: number[]) {
  await both(write, select(), ids);
  await twoLoops(write, ids);
}

export function noop() {
  return load(async () => []);
}

async function one() {
  await load(write);
}

export async function wrapped(ids: number[]) {
  for (const id of ids) await one();
}

async function mapped() {
  await load(write);
}

export function named(ids: number[]) {
  return ids.map(mapped);
}

async function forwardClosure(execute: Execute, ids: number[]) {
  const run = () => load(execute);
  for (const id of ids) await run();
}

export function viaClosure(ids: number[]) {
  return forwardClosure(write, ids);
}

function throughClosure(execute: Execute) {
  const read = () => load(execute);
  return read();
}

export async function shared(ids: number[]) {
  await throughClosure(write);
  for (const id of ids) await throughClosure(write);
}

function nested() {
  return load(write);
}

function wrapper() {
  return nested();
}

export function repeatedWrapper(ids: number[]) {
  return ids.map(wrapper);
}

const single = {
  map(callback: () => Promise<void>) {
    return callback();
  },
};

async function mappedOnce() {
  await load(write);
}

export function custom() {
  return single.map(mappedOnce);
}

function* lazy() {
  yield load(write);
}

function create() {
  return lazy();
}

export function suspended(ids: number[]) {
  return [ids.map(create), ids.map(lazy)];
}

async function customLooped() {
  await load(write);
}

export async function distinct(ids: number[]) {
  for (const id of ids) await single.map(customLooped);
}

function* consumed() {
  yield load(write);
}

function spread() {
  return [...consumed()];
}

export function now(ids: number[]) {
  return ids.map(spread);
}

const store = {
  map(callback: () => Promise<void>) {
    return callback;
  },
};

async function stored() {
  await load(write);
}

export function deferred(ids: number[]) {
  for (const id of ids) store.map(stored);
}

class Store {
  static get page() { return load(write); }
}
function getPage() { return Store.page; }
export function getterLoop(ids: number[]) {
  for (const id of ids) getPage();
}
async function pair(execute: Execute, ids: number[]) {
  for (const id of ids) await execute(id); for (const id of ids) await execute(id);
}
export async function checkPair(ids: number[]) {
  await pair(write, ids);
  await load(write); await load(write);
}

const skipped = {
  map(callback: () => Promise<void>, result = callback()) {
    return result;
  },
};

const dead = {
  map(callback: () => Promise<void>) {
    if (false) return callback();
  },
};

async function skippedDefault() {
  await load(write);
}

async function deadBranch() {
  await load(write);
}

export function neverCalled(ids: number[]) {
  for (const id of ids) {
    skipped.map(skippedDefault, Promise.resolve());
    dead.map(deadBranch);
  }
}

function fetchPage() {
  return load(write);
}
function omitted(page = fetchPage()) {
  return page;
}

function suppliedPage() {
  return load(write);
}
function supplied(page = suppliedPage()) {
  return page;
}

function explicit(page = load(write)) {
  return page;
}

async function defaultCallback() {
  await load(write);
}

export function defaults(ids: number[]) {
  for (const id of ids) {
    omitted();
    supplied(Promise.resolve());
    explicit(undefined);
    skipped.map(defaultCallback);
  }
}

function preset(page = load(write)) {
  return page;
}

function unset(page = load(write)) {
  return page;
}

function empty(page = load(write)) {
  return page;
}

export function bindings(ids: number[]) {
  const withValue = preset.bind(null, Promise.resolve());
  const withUndefined = unset.bind(null, undefined);
  const withoutPrefix = empty.bind(null);
  for (const id of ids) {
    withValue();
    withUndefined();
    withoutPrefix();
  }
}

export class Reader {
  read(page = load(write)) {
    return page;
  }

  supplied(page = load(write)) {
    return page;
  }

  run(ids: number[]) {
    for (const id of ids) {
      this.read();
      this.supplied(Promise.resolve());
    }
  }
}

import { beginTransaction } from "./db";

function log() {}
function ok() {
  return null;
}
function wrap(v: unknown) {
  return v;
}

function blockDirect(u: string) {
  return fetch(u);
}
const arrowDirect = (u: string) => fetch(u);

function blockCondLeft(c: boolean, u: string) {
  return c ? fetch(u) : ok();
}
const arrowCondLeft = (c: boolean, u: string) => (c ? fetch(u) : ok());

function blockCondRight(c: boolean, u: string) {
  return c ? ok() : fetch(u);
}
const arrowCondRight = (c: boolean, u: string) => (c ? ok() : fetch(u));

function blockLogicalRight(c: boolean, u: string) {
  return c && fetch(u);
}
const arrowLogicalRight = (c: boolean, u: string) => c && fetch(u);

function blockLogicalLeft(u: string) {
  return fetch(u) || ok();
}
const arrowLogicalLeft = (u: string) => fetch(u) || ok();

function blockSequenceLast(u: string) {
  return (log(), fetch(u));
}
const arrowSequenceLast = (u: string) => (log(), fetch(u));

function blockPromiseAll(u: string) {
  return Promise.all([fetch(u)]);
}
const arrowPromiseAll = (u: string) => Promise.all([fetch(u)]);

function blockPromiseSettled(u: string) {
  return Promise.allSettled([fetch(u)]);
}
const arrowPromiseSettled = (u: string) => Promise.allSettled([fetch(u)]);

function blockPromiseRace(u: string) {
  return Promise.race([fetch(u)]);
}
const arrowPromiseRace = (u: string) => Promise.race([fetch(u)]);

function blockPromiseAny(u: string) {
  return Promise.any([fetch(u)]);
}
const arrowPromiseAny = (u: string) => Promise.any([fetch(u)]);

function blockThen(u: string) {
  return fetch(u).then((r) => r);
}
const arrowThen = (u: string) => fetch(u).then((r) => r);

function blockCatch(u: string) {
  return fetch(u).catch(() => null);
}
const arrowCatch = (u: string) => fetch(u).catch(() => null);

function blockFinally(u: string) {
  return fetch(u).finally(() => {});
}
const arrowFinally = (u: string) => fetch(u).finally(() => {});

async function blockAwaitObj(u: string) {
  return { done: await fetch(u) };
}
const arrowAwaitObj = async (u: string) => ({ done: await fetch(u) });

async function blockAwaitArr(u: string) {
  return [await fetch(u)];
}
const arrowAwaitArr = async (u: string) => [await fetch(u)];

async function blockAwaitArg(u: string) {
  return wrap(await fetch(u));
}
const arrowAwaitArg = async (u: string) => wrap(await fetch(u));

function blockObjectLiteral(u: string) {
  return { pending: fetch(u) };
}
const arrowObjectLiteral = (u: string) => ({ pending: fetch(u) });

function blockArrayLiteral(u: string) {
  return [fetch(u)];
}
const arrowArrayLiteral = (u: string) => [fetch(u)];

function blockOrdinaryCallArg(u: string) {
  return wrap(fetch(u));
}
const arrowOrdinaryCallArg = (u: string) => wrap(fetch(u));

function blockSequenceEarlier(u: string) {
  return (fetch(u), ok());
}
const arrowSequenceEarlier = (u: string) => (fetch(u), ok());

function blockCondTest(u: string) {
  return fetch(u) ? ok() : ok();
}
const arrowCondTest = (u: string) => (fetch(u) ? ok() : ok());

function blockThenArg(u: string) {
  return Promise.resolve(1).then(wrap(fetch(u)) as never);
}
const arrowThenArg = (u: string) => Promise.resolve(1).then(wrap(fetch(u)) as never);

export async function returnedValueHelpersReport(c: boolean, u: string) {
  await using tx = await beginTransaction();
  await blockDirect(u);
  await arrowDirect(u);
  await blockCondLeft(c, u);
  await arrowCondLeft(c, u);
  await blockCondRight(c, u);
  await arrowCondRight(c, u);
  await blockLogicalRight(c, u);
  await arrowLogicalRight(c, u);
  await blockLogicalLeft(u);
  await arrowLogicalLeft(u);
  await blockSequenceLast(u);
  await arrowSequenceLast(u);
  await blockPromiseAll(u);
  await arrowPromiseAll(u);
  await blockPromiseSettled(u);
  await arrowPromiseSettled(u);
  await blockPromiseRace(u);
  await arrowPromiseRace(u);
  await blockPromiseAny(u);
  await arrowPromiseAny(u);
  await blockThen(u);
  await arrowThen(u);
  await blockCatch(u);
  await arrowCatch(u);
  await blockFinally(u);
  await arrowFinally(u);
  await blockAwaitObj(u);
  await arrowAwaitObj(u);
  await blockAwaitArr(u);
  await arrowAwaitArr(u);
  await blockAwaitArg(u);
  await arrowAwaitArg(u);
  await tx.commit();
}

export async function returnedValueHelpersClean(u: string) {
  await using tx = await beginTransaction();
  await blockObjectLiteral(u);
  await arrowObjectLiteral(u);
  await blockArrayLiteral(u);
  await arrowArrayLiteral(u);
  await blockOrdinaryCallArg(u);
  await arrowOrdinaryCallArg(u);
  await blockSequenceEarlier(u);
  await arrowSequenceEarlier(u);
  await blockCondTest(u);
  await arrowCondTest(u);
  await blockThenArg(u);
  await arrowThenArg(u);
  await tx.commit();
}

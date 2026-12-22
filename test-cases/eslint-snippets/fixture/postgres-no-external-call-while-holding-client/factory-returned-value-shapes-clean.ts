import { beginTransaction } from "./db";

function ok() {
  return null;
}
function wrap(v: unknown) {
  return v;
}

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

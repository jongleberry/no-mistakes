import { trpc } from "./client-api";

const unrelated = other;
unrelated.health.query();
const wrapped = mergeRouters(trpc);
wrapped.health.query();
const left = right;
const right = left;
left.health.query();
let mutable = trpc;
mutable = other;
mutable.health.query();

function nested() {
  const unrelated = trpc;
}

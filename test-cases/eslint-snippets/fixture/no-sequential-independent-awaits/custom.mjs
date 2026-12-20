async function load(flag) {
  await first(flag ? "a" : "b");
  await second();
}

import { requireAdmin as gate, getTranslations } from "./auth";
import { requireAdmin } from "./other";
import * as auth from "./auth";

async function protectedRead(params, route) {
  await gate();
  await read();
  const key = await params;
  await read();
  let user;
  user = await auth.requireAdmin();
  await read();
  await route.searchParams;
  await read();
}

async function independent() {
  await getTranslations();
  await read();
  await gate();
  await requireAdmin();
  await read();
}

async function shadowed(gate) {
  await gate();
  await read();
}
async function guarded(params, route) {
  let user;
  await start();
  const admin = await checkAccess();
  await read();
  user = await auth.checkAccess();
  await again();
  await params;
  await more();
  const slug = await route.slug;
  await translations();
  await settings();
  return [admin, user, slug];
}
async function computed() {
  await factory()();
  await auth["checkAccess"]();
  await read();
}
async function gatedTernaryConsequent(flag) {
  await (flag ? gate() : fallback());
  await read();
}
async function gatedTernaryAlternate(flag) {
  await (flag ? fallback() : auth.requireAdmin());
  await read();
}
async function gatedShortCircuitAnd(flag) {
  await (flag && checkAccess());
  await read();
}
async function gatedShortCircuitOr(flag) {
  await (flag || gate());
  await read();
}
async function gatedNullish(flag) {
  await (flag ?? auth.requireAdmin());
  await read();
}
async function gatedTernaryTest() {
  await (checkAccess() ? fallback() : other());
  await read();
}
async function awaitedGatedTernaryTest() {
  await ((await checkAccess()) ? first() : fallback());
  await read();
}
async function awaitedGatedTernaryConsequent(flag) {
  await (flag ? await gate() : fallback());
  await read();
}
async function awaitedGatedTernaryAlternate(flag) {
  await (flag ? fallback() : await auth.requireAdmin());
  await read();
}
async function awaitedGatedLogicalLeft() {
  await ((await checkAccess()) && first());
  await read();
}
async function awaitedGatedLogicalRight(flag) {
  await (flag && (await gate()));
  await read();
}
async function ordinaryLeadingExpressions(flag) {
  await (flag ? first() : second());
  await read();
}
async function ordinaryShortCircuit(flag) {
  await (flag && first());
  await read();
}
async function otherModuleLeadingGate(flag) {
  await (flag ? requireAdmin() : fallback());
  await read();
}

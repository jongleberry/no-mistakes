import sql from "sql-template-strings";
import { query } from "@example/db";
import {
  customAppender,
  directInCallback,
  forOfInCallback,
  localInCallback,
  localInValuesCallback,
  lockInCallbackBody,
  lockInCallbackDefault,
  logAliasedLogger,
  leakViaLocalArrow,
  logFormattedValues,
  logImportedDefault,
  logLevelsInCallback,
  logNullishDefault,
  logWithLocalArrow,
  plainBody,
  plainCallbackDefault,
  plainLocalInCallback,
  stringsInCallbackDefault,
  writerInCallback,
  writerOutsideCallback,
} from "./given-callback-helpers.mts";
import {
  countAll,
  listAll,
  lockedById,
  lockFilter,
  orderById,
  tenantFilter,
} from "./given-helpers.mts";
import { console as altConsole, JSON as altJson } from "./given-logger.mts";

export async function customAppends(id: string) {
  const returned = orderById(id);
  customAppender.append(returned);
  await query(returned); // GAP
  const control = orderById(id);
  customAppender.add(control);
  await query(control); // GAP
  const local = sql`SELECT id FROM orders WHERE id = ${id}`;
  customAppender.append(local);
  await query(local); // GAP
  const builder = sql`SELECT id FROM orders WHERE id = ${id}`;
  const extra = orderById(id);
  builder.append(extra);
  await query(extra); // CLEAN
  const composed = orderById(id);
  composed.append(sql` AND active = true`);
  await query(composed); // CLEAN
}

export async function callbacks(id: string, writer: { flush(): void }) {
  const a = orderById(id);
  plainBody(a);
  await query(a); // GAP
  const b = orderById(id);
  localInCallback(b);
  await query(b); // GAP
  const c = orderById(id);
  localInValuesCallback(c);
  await query(c); // GAP
  const d = orderById(id);
  forOfInCallback(d);
  await query(d); // GAP
  const e = orderById(id);
  directInCallback(e);
  await query(e); // GAP
  const f = orderById(id);
  writerInCallback(f, writer);
  await query(f); // GAP
  const g = orderById(id);
  writerOutsideCallback(g, writer);
  await query(g); // GAP
  const clean = orderById(id);
  plainLocalInCallback(clean);
  await query(clean); // CLEAN
}

export async function callbackDefaults(id: string) {
  const body = orderById(id);
  lockInCallbackBody(body);
  await query(body); // GAP
  const def = orderById(id);
  lockInCallbackDefault(def);
  await query(def); // GAP
  const strings = orderById(id);
  stringsInCallbackDefault(strings);
  await query(strings); // GAP
  const clean = orderById(id);
  plainCallbackDefault(clean);
  await query(clean); // CLEAN
}

export async function globalsControl(id: string) {
  const renamedConsole = orderById(id);
  altConsole.info(renamedConsole);
  await query(renamedConsole); // GAP
  const renamedJson = orderById(id);
  altJson.stringify(renamedJson);
  await query(renamedJson); // GAP
  const globalConsole = orderById(id);
  console.info(globalConsole);
  await query(globalConsole); // CLEAN
  const globalJson = orderById(id);
  JSON.stringify(globalJson);
  await query(globalJson); // CLEAN
}

export async function sharedFilter(tenant: string) {
  const filter = tenantFilter(tenant);
  const list = listAll();
  list.append(filter);
  const count = countAll();
  count.append(filter);
  await query(list); // CLEAN
  await query(count); // CLEAN

  const localFilter = tenantFilter(tenant);
  const first = listAll();
  first.append(localFilter);
  const localCount = sql`SELECT count(*) FROM orders`;
  localCount.append(localFilter);
  await query(first); // CLEAN
  await query(localCount); // CLEAN

  const lock = lockFilter();
  const lockedList = listAll();
  lockedList.append(lock);
  const lockedCount = countAll();
  lockedCount.append(lock);
  await query(lockedList); // LOCK
  await query(lockedCount); // LOCK
}

export async function callbackConstants(id: string) {
  const formatted = orderById(id);
  logFormattedValues(formatted);
  await query(formatted); // CLEAN
  const levels = orderById(id);
  logLevelsInCallback(levels);
  await query(levels); // CLEAN
  const nullish = orderById(id);
  logNullishDefault(nullish);
  await query(nullish); // CLEAN
  const imported = orderById(id);
  logImportedDefault(imported);
  await query(imported); // CLEAN
  const aliased = orderById(id);
  logAliasedLogger(aliased);
  await query(aliased); // CLEAN
  const locked = lockedById(id);
  logFormattedValues(locked);
  await query(locked); // LOCK
  const arrowClean = orderById(id);
  logWithLocalArrow(arrowClean);
  await query(arrowClean); // CLEAN
  const arrowLeak = orderById(id);
  leakViaLocalArrow(arrowLeak);
  await query(arrowLeak); // GAP
}

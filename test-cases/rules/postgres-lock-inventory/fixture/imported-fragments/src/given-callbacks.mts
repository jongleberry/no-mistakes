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
  plainBody,
  plainCallbackDefault,
  plainLocalInCallback,
  stringsInCallbackDefault,
  writerInCallback,
  writerOutsideCallback,
} from "./given-callback-helpers.mts";
import { orderById } from "./given-helpers.mts";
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

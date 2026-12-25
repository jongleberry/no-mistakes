// Each function has a gap that a rule cannot resolve. `baseline.json` was written
// before the rule followed a spread, and its keys must still match.
import { beginTransaction } from "@example/db";
import { publish } from "events";
import { runNested, runWith } from "../lib/items";

export async function unknownCallee(id: string) {
  await using tx = await beginTransaction();
  const first = { query: tx };
  await publish(id, { ...first, notify: false });
}

export async function unknownPosition(ids: string[]) {
  await using tx = await beginTransaction();
  const second = { query: tx };
  await publish(...ids, { ...second, notify: false });
}

export async function calledField() {
  await using tx = await beginTransaction();
  const third = { query: tx };
  const quiet = { ...third, notify: false };
  await quiet.query("SELECT id FROM items FOR UPDATE");
}

export async function copy(id: string) {
  await using tx = await beginTransaction();
  const fourth = { query: tx };
  const quiet = { ...fourth, notify: false };
  await publish(id, quiet);
  await publish(id, { ...quiet, urgent: true });
}

export async function property(id: string) {
  await using tx = await beginTransaction();
  const fifth = { query: tx };
  await publish(id, { queryOptions: fifth });
}

export async function inlineProperty(id: string) {
  await using sixth = await beginTransaction();
  await publish(id, { queryOptions: { query: sixth } });
}

export async function propertyOfConst(id: string) {
  await using tx = await beginTransaction();
  const seventh = { query: tx };
  const input = { queryOptions: seventh };
  await publish(id, input);
}

export async function helperOutside(id: string, run: any) {
  await using tx = await beginTransaction();
  const eighth = { query: tx };
  await runWith(id, { ...eighth, notify: false }, run);
}

export async function nestedHelperOutside(id: string, run: any) {
  await using tx = await beginTransaction();
  const ninth = { query: tx };
  await runNested(id, { queryOptions: ninth }, run);
}

export async function toHelper(id: string) {
  await using tx = await beginTransaction();
  await copiesParameter(id, { query: tx });
  await spreadsObject(id, tx);
  await defaultsParameter(id, { query: tx });
}

async function copiesParameter(id: string, tenth: any) {
  const quiet = { ...tenth, notify: false };
  await publish(id, quiet);
}

async function spreadsObject(id: string, query: any) {
  const eleventh = { query };
  await publish(id, { ...eleventh, notify: false });
}

async function defaultsParameter(id: string, twelfth: any) {
  await publish(id, { ...(twelfth ?? {}), notify: false });
}

export async function changedCopy(id: string) {
  await using tx = await beginTransaction();
  const thirteenth = { query: tx };
  const last: any = { query: null };
  last.query = await tx.savepoint();
  await publish(id, { ...thirteenth, ...last });
}

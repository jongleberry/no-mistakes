import { query, type QueryExecutor } from "@example/db";
import { audit } from "@other/pkg";

let savedArgs: unknown;

export async function stub(...handles: QueryExecutor[]) {
  for (const handle of handles) {
    handle.query = async () => [];
  }
}

export async function stubIndex(...args: QueryExecutor[]) {
  args[0].query = async () => [];
}

export async function stubDestruct(...args: QueryExecutor[]) {
  const [tx] = args;
  tx.query = async () => [];
}

export async function stubStore(...args: QueryExecutor[]) {
  savedArgs = args;
}

export async function logRest(label: string, ...rest: unknown[]) {
  audit(label, rest);
}

export async function stubArguments(_tx: QueryExecutor) {
  (arguments[0] as QueryExecutor).query = async () => [];
}

export async function stubArrowArguments(_tx: QueryExecutor) {
  const read = () => (arguments[0] as QueryExecutor).query;
  void read();
}

export async function restTrailing(tx: QueryExecutor, ...tags: string[]) {
  void tags;
  await tx.query("SELECT 1");
}

export async function nestedFnArguments(tx: QueryExecutor) {
  function count() {
    return arguments.length;
  }
  void count();
  await tx.query("SELECT 1");
}

export async function patchNested(job: { ctx: { id: string; tx: QueryExecutor } }) {
  job.ctx.tx.query = async () => [];
}

export async function mutateSecond(
  first: QueryExecutor,
  second: QueryExecutor | null,
) {
  await first.query("SELECT 1");
  if (second) {
    second.query = async () => [];
  }
}

export async function touchTx(ctx: { id: string; tx: QueryExecutor }) {
  await query("UPDATE items SET archived = true WHERE id = $1", [ctx.id], {
    query: ctx.tx,
  });
}

export function keepSavedArgs() {
  return savedArgs;
}

export async function stubArgsInObject(_tx: QueryExecutor) {
  const ctx = { tx: _tx, args: arguments };
  void ctx;
}

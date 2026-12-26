// Transaction callbacks passed by name or destructuring their parameter.
// Each locking or gap case sits beside its clean twin.
import { beginTransaction, note, onCommit } from "@example/db";
import {
  archiveItem,
  cleanByPos,
  importedCleanCallback,
  importedCleanDestructured,
  importedLockCallback,
  importedLockDestructured,
  lockByPos,
  lockItem,
} from "../lib/callbacks";

declare function buildSql(id: string): string;
declare function getCallback(): any;
declare const fallback: any;

function afterCommit() {
  note("done");
}

async function lockCallback(inner: any) {
  await inner("SELECT id FROM items FOR UPDATE");
}

async function cleanCallback(inner: any) {
  await inner("SELECT id FROM items");
}

export async function byName() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, lockCallback);
}

export async function byNameClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, cleanCallback);
}

export async function byNameDirectTx() {
  await using tx = await beginTransaction();
  await beginTransaction(tx, lockCallback);
}

export async function byNameDirectTxClean() {
  await using tx = await beginTransaction();
  await beginTransaction(tx, cleanCallback);
}

export async function byNameSpread() {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await beginTransaction({ ...settings }, lockCallback);
}

export async function byNameSpreadClean() {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await beginTransaction({ ...settings }, cleanCallback);
}

export async function byNameImported() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, importedLockCallback);
}

export async function byNameImportedClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, importedCleanCallback);
}

export async function byNameLocalConst() {
  await using tx = await beginTransaction();
  const run = async (inner: any) => {
    await inner("SELECT id FROM items FOR UPDATE");
  };
  await beginTransaction({ query: tx }, run);
}

export async function byNameLocalConstClean() {
  await using tx = await beginTransaction();
  const run = async (inner: any) => {
    await inner("SELECT id FROM items");
  };
  await beginTransaction({ query: tx }, run);
}

async function joinByName(query: any) {
  await beginTransaction({ query }, lockCallback);
}

async function joinByNameClean(query: any) {
  await beginTransaction({ query }, cleanCallback);
}

export async function byNameHelper() {
  await using tx = await beginTransaction();
  await joinByName(tx);
}

export async function byNameHelperClean() {
  await using tx = await beginTransaction();
  await joinByNameClean(tx);
}

export async function byNameUnreadableParam(cb: any) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, cb);
}

export async function byNameUnreadableDirectTx(cb: any) {
  await using tx = await beginTransaction();
  await beginTransaction(tx, cb);
}

export async function byNameUnreadableExpr() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, getCallback());
}

export async function destructured() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM items FOR UPDATE");
  });
}

export async function destructuredClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM items");
  });
}

export async function destructuredRenamed() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query: run }: any) => {
    await run("SELECT id FROM items FOR UPDATE");
  });
}

export async function destructuredRenamedClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query: run }: any) => {
    await run("SELECT id FROM items");
  });
}

export async function destructuredDynamic(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query(buildSql(id));
  });
}

export async function destructuredCallsHelper(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await lockItem(id, { query });
    await lockByPos(id, query);
  });
}

export async function destructuredCallsHelperClean(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await archiveItem(id, { query });
    await cleanByPos(id, query);
  });
}

async function joinDestructured(tx: any) {
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM items FOR UPDATE");
  });
}

async function joinDestructuredClean(tx: any) {
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM items");
  });
}

export async function destructuredHelper() {
  await using tx = await beginTransaction();
  await joinDestructured(tx);
}

export async function destructuredHelperClean() {
  await using tx = await beginTransaction();
  await joinDestructuredClean(tx);
}

export async function destructuredByName() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, importedLockDestructured);
}

export async function destructuredByNameClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, importedCleanDestructured);
}

export async function destructuredWrongProperty() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ run }: any) => {
    await run("SELECT id FROM items FOR UPDATE");
  });
}

export async function destructuredArrayPattern() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ([inner]: any) => {
    await inner("SELECT id FROM items FOR UPDATE");
  });
}

export async function destructuredNestedPattern() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query: { run } }: any) => {
    await run("SELECT id FROM items FOR UPDATE");
  });
}

export async function onCommitQuiet(id: string) {
  await using tx = await beginTransaction();
  onCommit({ query: tx }, () => note(id));
  onCommit({ query: tx }, afterCommit);
}

export async function destructuredTaggedTemplate() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query`SELECT id FROM items FOR UPDATE`;
  });
}

export async function destructuredTaggedTemplateClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query`SELECT id FROM items`;
  });
}

export async function destructuredFunctionExpr() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function ({ query }: any) {
    await query("SELECT id FROM items FOR UPDATE");
  });
}

export async function destructuredFunctionExprClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function ({ query }: any) {
    await query("SELECT id FROM items");
  });
}

export async function destructuredDefaultsAndRest() {
  await using tx = await beginTransaction();
  await beginTransaction(
    { query: tx },
    async ({ query = fallback, ...rest }: any = {}, extra = 1, ...more: any[]) => {
      await query("SELECT id FROM items FOR UPDATE");
      void rest;
      void extra;
      void more;
    },
  );
}

export async function destructuredDefaultsAndRestClean() {
  await using tx = await beginTransaction();
  await beginTransaction(
    { query: tx },
    async ({ query = fallback, ...rest }: any = {}, extra = 1, ...more: any[]) => {
      await query("SELECT id FROM items");
      void rest;
      void extra;
      void more;
    },
  );
}

export async function destructuredRestQuery() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ label, ...rest }: any) => {
    await rest.query("SELECT id FROM items FOR UPDATE");
    void label;
  });
}

export async function destructuredRestQueryClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ label, ...rest }: any) => {
    await rest.query("SELECT id FROM items");
    void label;
  });
}

export async function destructuredRestOnlyParam() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (...args: any[]) => {
    void args;
  });
}

export async function byNameUnreadableSpread(cb: any) {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await beginTransaction({ ...settings }, cb);
}

export async function byNameUnreadableRepeatedKey(cb: any) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx, query: tx }, cb);
}

export async function emptyArrowClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async () => {
    note("done");
  });
}

export async function emptyFunctionExprClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function () {
    note("done");
  });
}

export async function emptyFunctionExprNestedArgsClean() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function () {
    function inner() {
      return arguments.length;
    }
    note(String(inner()));
  });
}

export async function emptyFunctionExprUsesArguments() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function () {
    await arguments[0]("SELECT id FROM items FOR UPDATE");
  });
}

export async function emptyFunctionExprArrowUsesArguments() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async function () {
    const run = () => arguments[0]("SELECT id FROM items FOR UPDATE");
    await run();
  });
}

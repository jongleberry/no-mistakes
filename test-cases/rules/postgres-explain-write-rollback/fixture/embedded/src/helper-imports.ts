import { type PoolClient } from "@acme/db";
import withDefaultRollback, { default as aliasedDefault } from "@acme/db/testing";
import * as dbTest from "@acme/db/testing";
import * as txHelper from "./tx-helper";
import otherDefault from "@acme/other-testing";
import * as otherNs from "@acme/other-testing";

export async function cleanDefaultImportHelper() {
  await withDefaultRollback(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 201");
  });
}

export async function unsafeDefaultImportCommit() {
  await withDefaultRollback(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 202");
    await tx.query("COMMIT");
  });
}

export async function cleanAliasedDefaultImportHelper() {
  await aliasedDefault(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 203");
  });
}

export async function unsafeAliasedDefaultImportCommit() {
  await aliasedDefault(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 204");
    await tx.query("COMMIT");
  });
}

export async function cleanNamespaceDefaultHelper() {
  await dbTest.default(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 205");
  });
}

export async function cleanNamespaceComputedDefaultHelper() {
  await dbTest["default"](async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 206");
  });
}

export async function unsafeNamespaceDefaultCommit() {
  await dbTest.default(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 207");
    await tx.query("COMMIT");
  });
}

export async function cleanNamespaceNamedHelper() {
  await dbTest.withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 208");
  });
}

export async function cleanNamespaceComputedNamedHelper() {
  await dbTest["withRolledBackTransaction"](async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 209");
  });
}

export async function cleanNamespaceRelativeHelper() {
  await txHelper.runRolledBack("probe", async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 210");
  });
}

export async function unsafeNamespaceNamedCommit() {
  await dbTest.withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 211");
    await tx.query("COMMIT");
  });
}

export async function unsafeShadowedDefaultParam(
  withDefaultRollback: (fn: (tx: PoolClient) => Promise<void>) => Promise<void>,
) {
  await withDefaultRollback(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 212");
  });
}

export async function unsafeShadowedDefaultLocal() {
  const withDefaultRollback = async (fn: (tx: PoolClient) => Promise<void>) => {
    await fn({} as PoolClient);
  };
  await withDefaultRollback(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 213");
  });
}

export async function unsafeShadowedNamespaceParam(
  dbTest: { withRolledBackTransaction: (fn: (tx: PoolClient) => Promise<void>) => Promise<void> },
) {
  await dbTest.withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 214");
  });
}

export async function unsafeShadowedNamespaceLocal() {
  const dbTest = {
    default: async (fn: (tx: PoolClient) => Promise<void>) => {
      await fn({} as PoolClient);
    },
  };
  await dbTest.default(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 215");
  });
}

export async function unsafeDefaultImportOtherModule() {
  await otherDefault(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 216");
  });
}

export async function unsafeNamespaceOtherModule() {
  await otherNs.withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 217");
  });
}

export async function unsafeNamespaceUnconfiguredExport() {
  await dbTest.unconfiguredHelper(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 218");
  });
}

export async function unsafeNamespaceDynamicMember(key: string) {
  await (dbTest as Record<string, (fn: (tx: PoolClient) => Promise<void>) => Promise<void>>)[key](
    async (tx: PoolClient) => {
      await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 219");
    },
  );
}

export async function unsafeNamespaceDirectCall() {
  await (dbTest as unknown as (fn: (tx: PoolClient) => Promise<void>) => Promise<void>)(
    async (tx: PoolClient) => {
      await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 220");
    },
  );
}

export async function unsafeDefaultImportMemberCall() {
  await (
    withDefaultRollback as unknown as {
      default: (fn: (tx: PoolClient) => Promise<void>) => Promise<void>;
    }
  ).default(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 221");
  });
}

export async function unsafeNamespaceNestedMemberCall() {
  await (
    dbTest as unknown as {
      nested: {
        withRolledBackTransaction: (fn: (tx: PoolClient) => Promise<void>) => Promise<void>;
      };
    }
  ).nested.withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 222");
  });
}

import { beginTransaction, type QueryExecutor } from "@example/db";

async function plainSelect(tx: QueryExecutor) {
  return tx.query("SELECT id FROM accounts WHERE id = $1", [1]);
}

function yieldsExecutor(tx: QueryExecutor) {
  function* stream() {
    yield tx;
  }
  return stream().next();
}

function capturesInClassMethod(tx: QueryExecutor) {
  class Runner {
    run() {
      return tx;
    }
  }
  return new Runner();
}

function capturesInClassField(tx: QueryExecutor) {
  class Holder {
    executor = tx;
  }
  return new Holder();
}

function usesDestructuringDefault(
  tx: QueryExecutor,
  opts: { fallback?: QueryExecutor },
) {
  const { fallback = tx } = opts;
  return fallback;
}

export async function run(opts: { fallback?: QueryExecutor }) {
  await using tx = await beginTransaction();
  await plainSelect(tx);
  yieldsExecutor(tx);
  capturesInClassMethod(tx);
  capturesInClassField(tx);
  usesDestructuringDefault(tx, opts);
}

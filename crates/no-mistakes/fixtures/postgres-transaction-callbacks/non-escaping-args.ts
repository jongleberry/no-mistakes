import { beginTransaction, type TransactionQuery } from '@example/db';
import { Holder } from '@example/holder';

export async function run(flag: boolean) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((tx: unknown, ...rest: unknown[]) => [tx, rest]);
    new Holder(function (tx: unknown, ...rest: unknown[]) {
      const local = tx;
      return [local, rest];
    });
    new Holder(tx !== undefined);
    new Holder(!tx);
    new Holder(tx ? 'yes' : 'no');
    new Holder((tx, 'done'));
    new Holder(await tx.query('SELECT 1'));
    await tx.query('SELECT id FROM users');
    new Holder({ tx: flag ? tx : null });
    await tx.query('SELECT id FROM orders');
  });
}

export async function blockShadowEscape(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      {
        const tx = other;
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM invoices');
  });
}

export async function boundClosureEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((() => tx).bind(null));
    await tx.query('SELECT id FROM payments');
  });
}

export async function calledClosureEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((() => tx).call(null));
    await tx.query('SELECT id FROM refunds');
  });
}

export async function appliedClosureEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((() => tx).apply(null, []));
    await tx.query('SELECT id FROM credits');
  });
}

export async function blockVarShadowPreservesTransaction(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      {
        var tx = other;
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM balances');
  });
}

export async function nestedFunctionVarShadowEscape(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      function inner() {
        var tx = other;
        void tx;
      }
      inner();
      return tx;
    });
    await tx.query('SELECT id FROM ledger');
  });
}

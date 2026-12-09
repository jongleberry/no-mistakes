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

export async function forOfLexicalShadowEscape(items: unknown[]) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      for (const tx of items) {
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM refunds_after_for_of');
  });
}

export async function forOfLexicalShadowPreservesTransaction(items: unknown[]) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      for (const tx of items) {
        return tx;
      }
      return null;
    });
    await tx.query('SELECT id FROM balances_in_for_of');
  });
}

export async function forInLexicalShadowEscape(record: Record<string, unknown>) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      for (const tx in record) {
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM refunds_after_for_in');
  });
}

export async function forLoopLexicalShadowEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      for (let tx = 0; tx < 1; tx++) {
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM refunds_after_for_let');
  });
}

export async function forLoopVarShadowPreservesTransaction(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      for (var tx = other; false; ) {
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM balances_after_for_var');
  });
}

export async function switchCaseLexicalShadowEscape(flag: boolean, other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      switch (flag) {
        case true:
          let tx = other;
          void tx;
          break;
      }
      return tx;
    });
    await tx.query('SELECT id FROM refunds_after_switch_let');
  });
}

export async function switchCaseLexicalShadowPreservesTransaction(flag: boolean, other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      switch (flag) {
        case true:
          const tx = other;
          return tx;
      }
      return null;
    });
    await tx.query('SELECT id FROM balances_in_switch_const');
  });
}

export async function switchDiscriminantEscape(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      switch (tx) {
        default: {
          const tx = other;
          return tx;
        }
      }
    });
    await tx.query('SELECT id FROM refunds_switch_discriminant');
  });
}

export async function catchParamShadowEscape(run: () => void) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      try {
        run();
      } catch (tx) {
        void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM refunds_after_catch');
  });
}

export async function catchParamShadowPreservesTransaction(run: () => void) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      try {
        run();
      } catch (tx) {
        return tx;
      }
      return null;
    });
    await tx.query('SELECT id FROM balances_in_catch');
  });
}

export async function hoistedVarBeforeDeclaration(other: unknown) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      const saved = tx;
      if (other) {
        var tx = other;
      }
      return saved;
    });
    await tx.query('SELECT id FROM hoisted_local');
  });
}

export async function namedFunctionExpression() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(function tx() { return tx; });
    await tx.query('SELECT id FROM named_function');
  });
}

export async function anonymousFunctionEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(function () { return tx; });
    await tx.query('SELECT id FROM anonymous_function');
  });
}

export async function arrowDefaultEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((value = tx) => value);
    await tx.query('SELECT id FROM arrow_default');
  });
}

export async function functionDefaultEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(function (value = tx) { return value; });
    await tx.query('SELECT id FROM function_default');
  });
}

export async function defaultSeesOuterBeforeBodyVar() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder((value = tx) => { var tx; return value; });
    await tx.query('SELECT id FROM default_before_body');
  });
}

export async function destructuredDefaultEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(({ value = tx } = {}) => value);
    await tx.query('SELECT id FROM destructured_default');
  });
}


export async function declarationDefaultEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      const { executor = tx } = {};
      return executor;
    });
    await tx.query('SELECT id FROM declaration_default');
  });
}

export async function functionDeclarationShadowsTransaction() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      const saved = tx;
      function tx() {}
      return saved;
    });
    await tx.query('SELECT id FROM function_declaration_shadow');
  });
}

export async function blockFunctionDoesNotShadowOuter() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      { function tx() {} void tx; }
      return tx;
    });
    await tx.query('SELECT id FROM block_function_escape');
  });
}

export async function switchFunctionDoesNotShadowOuter(flag: boolean) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      switch (flag) {
        case true:
          function tx() {}
          void tx;
      }
      return tx;
    });
    await tx.query('SELECT id FROM switch_function_escape');
  });
}

export async function blockFunctionRemainsLocal() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      { return tx; function tx() {} }
    });
    await tx.query('SELECT id FROM block_function_local');
  });
}

export async function switchFunctionRemainsLocal(flag: boolean) {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      switch (flag) {
        case true:
          return tx;
        default:
          function tx() {}
      }
      return null;
    });
    await tx.query('SELECT id FROM switch_function_local');
  });
}

export async function classDeclarationShadowsTransaction() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      class tx {}
      return tx;
    });
    await tx.query('SELECT id FROM class_declaration_shadow');
  });
}

export async function lexicalShadowBeforeDeclaration() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      const read = () => tx;
      const tx = 0;
      return read;
    });
    await tx.query('SELECT id FROM lexical_predeclare');
  });
}

export async function classStaticBlockVarDoesNotShadowCallback() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      class Local {
        static {
          var tx = 0;
          void tx;
        }
      }
      return tx;
    });
    await tx.query('SELECT id FROM static_block_outer');
  });
}

export async function classStaticBlockVarStaysLocal() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      class Local {
        static {
          var tx = 0;
          return tx;
        }
      }
      return null;
    });
    await tx.query('SELECT id FROM static_block_local');
  });
}

export async function namedClassExpressionStaysLocal() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(class tx {
      read() {
        return tx;
      }
    });
    await tx.query('SELECT id FROM class_expression_local');
  });
}

export async function anonymousClassExpressionEscapes() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(class {
      read() {
        return tx;
      }
    });
    await tx.query('SELECT id FROM class_expression_outer');
  });
}

export async function deferredMemberReceiverEscapes() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => tx.query('SELECT 1'));
    await tx.query('SELECT id FROM deferred_member_receiver');
  });
}

export async function eagerMemberReceiverDoesNotEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(tx.query('SELECT 1'));
    await tx.query('SELECT id FROM eager_member_receiver');
  });
}

export async function escapingCallbackOptionReceiverInvalidates() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => tx.query('SELECT 1', { transaction: tx }));
    await tx.query('SELECT id FROM escaping_option_callback');
  });
}

export async function unaryWrappedDeferredReceiverEscapes() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => {
      void tx.query('SELECT 1');
    });
    await tx.query('SELECT id FROM unary_wrapped_receiver');
  });
}

export async function classStaticBlockHoistedVarStaysLocal() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(class {
      static {
        void tx;
        var tx = 0;
      }
    });
    await tx.query('SELECT id FROM static_block_hoisted_local');
  });
}

export async function typeofDeferredReceiverDoesNotEscape() {
  await beginTransaction(async (tx: TransactionQuery) => {
    new Holder(() => typeof tx);
    await tx.query('SELECT id FROM typeof_deferred_receiver');
  });
}

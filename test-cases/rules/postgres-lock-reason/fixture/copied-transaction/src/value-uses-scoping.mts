// Scoping forms for value-use exemptions and clean twins.
import assert from 'http-assert'
import { beginTransaction, type TransactionQuery } from '@app/db'
import { unknownHelper } from '@app/opaque'

// Shadowed twins that must be reported.
export async function constBeforeNestedFnTwin() {
  await using query = await beginTransaction()
  const run = () => assert(query)
  const assert = unknownHelper
  run()
}

export async function letInBlockBeforeNestedFnTwin() {
  await using query = await beginTransaction()
  {
    const run = () => assert(query)
    let assert = unknownHelper
    run()
  }
}

export async function classInBlockBeforeNestedFnTwin() {
  await using query = await beginTransaction()
  {
    const run = () => assert.ok(query)
    class assert {
      static ok(tx: TransactionQuery) {
        return unknownHelper(tx)
      }
    }
    run()
  }
}

export const arrowLexicalConstTwin = async () => {
  await using query = await beginTransaction()
  const run = () => assert(query)
  const assert = unknownHelper
  run()
}

export async function staticBlockVarTwin() {
  await using query = await beginTransaction()
  class Holder {
    static {
      var assert = unknownHelper
      assert(query)
    }
  }
  void Holder
}

export async function staticBlockFnTwin() {
  await using query = await beginTransaction()
  class Holder {
    static {
      assert(query)
      function assert(tx: TransactionQuery) {
        return unknownHelper(tx)
      }
    }
  }
  void Holder
}

function runWithParam(query: TransactionQuery, assert: typeof unknownHelper) {
  assert(query)
}

export async function paramShadowTwin() {
  await using query = await beginTransaction()
  runWithParam(query, unknownHelper)
}

function runWithDestructured(
  query: TransactionQuery,
  { assert }: { assert: typeof unknownHelper },
) {
  assert(query)
}

export async function destructuredParamShadowTwin() {
  await using query = await beginTransaction()
  runWithDestructured(query, { assert: unknownHelper })
}

export async function destructuredConstShadowTwin() {
  await using query = await beginTransaction()
  const run = () => assert(query)
  const { assert } = { assert: unknownHelper }
  run()
}

export async function catchShadowTwin() {
  await using query = await beginTransaction()
  try {
    throw unknownHelper
  } catch (assert) {
    ;(assert as typeof unknownHelper)(query)
  }
}

export async function forOfHeadShadowTwin() {
  await using query = await beginTransaction()
  for (const assert of [unknownHelper]) {
    assert(query)
  }
}

export async function forOfDestructuredHeadShadowTwin() {
  await using query = await beginTransaction()
  for (const { assert } of [{ assert: unknownHelper }]) {
    assert(query)
  }
}

export async function switchLexicalShadowTwin(flag: boolean) {
  await using query = await beginTransaction()
  switch (flag) {
    case true: {
      break
    }
    case false:
      const run = () => assert(query)
      run()
      break
    default:
      const assert = unknownHelper
      void assert
      break
  }
}

export async function namedFnExprShadowTwin() {
  await using query = await beginTransaction()
  const run = function assert(tx: TransactionQuery) {
    assert(tx)
  }
  run(query)
}

export async function namedClassExprShadowTwin() {
  await using query = await beginTransaction()
  const Box = class assert {
    static run(tx: TransactionQuery) {
      assert.ok(tx)
    }
    static ok(tx: TransactionQuery) {
      return unknownHelper(tx)
    }
  }
  Box.run(query)
}

// Clean twins where the imported assertion is not shadowed.
export async function staticBlockVarCleanTwin() {
  await using query = await beginTransaction()
  class Box {
    static {
      var assert = unknownHelper
      void assert
    }
    static {
      assert(query, 500, 'ok')
    }
  }
  void Box
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function staticBlockFnCleanTwin() {
  await using query = await beginTransaction()
  class Box {
    static {
      function assert() {}
      void assert
    }
    static {
      assert(query, 500, 'ok')
    }
  }
  void Box
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function blockLexicalCleanTwin() {
  await using query = await beginTransaction()
  {
    const assert = unknownHelper
    void assert
  }
  {
    let assert = unknownHelper
    void assert
  }
  {
    class assert {}
    void assert
  }
  {
    function assert() {}
    void assert
  }
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function forOfHeadCleanTwin() {
  await using query = await beginTransaction()
  for (const assert of [unknownHelper]) {
    void assert
  }
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function catchCleanTwin() {
  await using query = await beginTransaction()
  try {
    throw unknownHelper
  } catch (assert) {
    void assert
  }
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function namedFnExprCleanTwin() {
  await using query = await beginTransaction()
  const noop = function assert() {}
  void noop
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function namedClassExprCleanTwin() {
  await using query = await beginTransaction()
  const Box = class assert {}
  void Box
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

export async function unshadowedParamCleanTwin(other: number) {
  await using query = await beginTransaction()
  void other
  assert(query, 500, 'ok')
  await query.query('SELECT 1')
}

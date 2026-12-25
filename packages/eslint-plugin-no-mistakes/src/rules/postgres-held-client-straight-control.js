"use strict";

const {
  connectPoolName,
  identName,
  isFactoryCall,
  isPoolNew,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const { bindingVariable, holdsForIdentifier } = require("./postgres-held-client-configured-callee");
const {
  factoryHoldsOnly,
  matchCheckoutHelperCall,
  matchFactoryCall,
  unionFactoryHolds,
} = require("./postgres-held-client-straight-factory");
const {
  PRESERVE_TX_BARRIER,
  dropEndedInSubtree,
  scanExpr,
} = require("./postgres-held-client-straight-expr");

function scanIf(stmt, localPools, ctx, holds, exits, scanList, scanNested) {
  if (exits) exits.throws.push(...factoryHoldsOnly(holds));
  scanExpr(stmt.test, holds, localPools, ctx);
  scanNested(stmt.test, localPools, ctx);
  const base = factoryHoldsOnly(holds);
  const yes = scanBranch(stmt.consequent, localPools, ctx, base, exits, scanList);
  const no = stmt.alternate
    ? scanBranch(stmt.alternate, localPools, ctx, base, exits, scanList)
    : { holds: base, fellThrough: true };
  if (!yes.fellThrough && !no.fellThrough) return { holds: [], fellThrough: false };
  const next =
    yes.fellThrough && no.fellThrough
      ? unionFactoryHolds(yes.holds, no.holds)
      : yes.fellThrough
        ? yes.holds
        : no.holds;
  return { holds: next, fellThrough: true };
}

function scanBranch(node, pools, ctx, base, exits, scanList) {
  const list = node.type === "BlockStatement" ? node.body : [node];
  return scanList(list, pools, ctx, base, exits, true);
}

function scanTry(stmt, pools, ctx, base, outerExits, scanList) {
  const tryExits = { throws: [], returns: [] };
  const tried = scanList(stmt.block.body, pools, ctx, base, tryExits, true);
  let after = tried.fellThrough ? tried.holds : [];
  let fellThrough = tried.fellThrough;
  let abruptReturns = unionFactoryHolds([], tryExits.returns);
  let abruptThrows = [];
  if (stmt.handler) {
    const caughtBase = unionFactoryHolds([], tryExits.throws);
    const catchExits = { throws: [], returns: [] };
    const caught = scanList(stmt.handler.body.body, pools, ctx, caughtBase, catchExits, true);
    if (caught.fellThrough) {
      after = fellThrough ? unionFactoryHolds(after, caught.holds) : caught.holds;
      fellThrough = true;
    }
    abruptReturns = unionFactoryHolds(abruptReturns, catchExits.returns);
    abruptThrows = unionFactoryHolds(abruptThrows, catchExits.throws);
  } else {
    abruptThrows = unionFactoryHolds([], tryExits.throws);
  }
  if (stmt.finalizer) {
    const abrupt = unionFactoryHolds(abruptThrows, abruptReturns);
    const finBase = unionFactoryHolds(after, abrupt);
    const fin = scanList(stmt.finalizer.body, pools, ctx, finBase, outerExits, true);
    if (outerExits && fin.fellThrough) {
      const alive = new Set(fin.holds.map((hold) => hold.id));
      outerExits.throws.push(...abruptThrows.filter((hold) => alive.has(hold.id)));
      outerExits.returns.push(...abruptReturns.filter((hold) => alive.has(hold.id)));
    }
    if (!fellThrough || !fin.fellThrough) return { holds: [], fellThrough: false };
    const afterIds = new Set(after.map((hold) => hold.id));
    const abruptOnly = new Set(
      abrupt.filter((hold) => !afterIds.has(hold.id)).map((hold) => hold.id),
    );
    return {
      holds: fin.holds.filter((hold) => !abruptOnly.has(hold.id)),
      fellThrough: true,
    };
  }
  if (outerExits) {
    outerExits.throws.push(...abruptThrows);
    outerExits.returns.push(...abruptReturns);
  }
  return { holds: after, fellThrough };
}

function matchCheckout(init, localPools, ctx) {
  return matchCheckoutHelperCall(
    init,
    localPools,
    ctx.imports,
    ctx.locals,
    ctx.env,
    ctx.context,
    ctx.external,
  );
}

function scanVariableDeclaration(stmt, holds, localPools, ctx, scopeId, exits, scanNested, txOnly) {
  let current = holds;
  const binding =
    stmt.kind === "const" ||
    stmt.kind === "let" ||
    stmt.kind === "using" ||
    stmt.kind === "await using";
  const scoped = stmt.kind === "using" || stmt.kind === "await using";
  for (const declarator of stmt.declarations) {
    if (exits && declarator.init) exits.throws.push(...factoryHoldsOnly(current));
    const uncertain = scanExpr(declarator.init, current, localPools, ctx);
    if (uncertain) current = factoryHoldsOnly(current);
    scanNested(declarator.init, localPools, ctx);
    const name = identName(declarator.id);
    if (!binding || !name) continue;
    if (
      isPoolNew(declarator.init, ctx.imports, ctx.env, ctx.context) ||
      isFactoryCall(declarator.init, ctx.imports, ctx.locals, ctx.env, ctx.context) ||
      localPools.has(identName(declarator.init))
    ) {
      localPools.set(name, true);
    }
    const variable = bindingVariable(declarator.id, ctx.context);
    const factory = matchFactoryCall(declarator.init, ctx.imports, ctx.env, ctx.context);
    if (factory) {
      const id = ctx.nextId();
      current.push({ name, pool: null, id, factory, scopeId: scoped ? scopeId : 0, variable });
      continue;
    }
    const aliases = holdsForIdentifier(current, declarator.init, ctx.context);
    if (txOnly) {
      for (const a of aliases) if (a.factory || a.isTx) current.push({ ...a, name, variable });
      continue;
    }
    const checkout = matchCheckout(declarator.init, localPools, ctx);
    if (checkout) {
      current.push({ name, pool: checkout.pool, id: ctx.nextId(), variable });
      continue;
    }
    const pool = connectPoolName(declarator.init, localPools);
    if (pool) current.push({ name, pool, id: ctx.nextId(), variable });
    else for (const a of aliases) current.push({ ...a, name, variable });
  }
  return current;
}

function scanAssignment(stmt, holds, localPools, ctx, txOnly) {
  const expr = unwrap(stmt.type === "ExpressionStatement" ? stmt.expression : null);
  if (expr?.type !== "AssignmentExpression") return null;
  const assigned = identName(expr.left);
  if (!assigned) return null;
  const variable = bindingVariable(expr.left, ctx.context);
  for (let i = holds.length - 1; i >= 0; i -= 1) {
    const h = holds[i];
    if (variable ? h.variable === variable : h.name === assigned && !h.variable) {
      holds.splice(i, 1);
    }
  }
  localPools.delete(assigned);
  if (expr.operator !== "=") return assigned;
  const factory = matchFactoryCall(expr.right, ctx.imports, ctx.env, ctx.context);
  if (factory) {
    holds.push({ name: assigned, pool: null, id: ctx.nextId(), factory, scopeId: 0, variable });
  } else if (!txOnly) {
    const checkout = matchCheckout(expr.right, localPools, ctx);
    if (checkout) holds.push({ name: assigned, pool: checkout.pool, id: ctx.nextId(), variable });
  }
  return assigned;
}

function afterBarrier(stmt, holds, ctx) {
  if (!PRESERVE_TX_BARRIER.has(stmt.type)) return [];
  const next = factoryHoldsOnly(holds);
  dropEndedInSubtree(stmt, next, ctx);
  return next;
}

function statementExpr(stmt) {
  if (stmt.type === "ExpressionStatement") return stmt.expression;
  return stmt.type === "ReturnStatement" || stmt.type === "ThrowStatement" ? stmt.argument : null;
}

module.exports = {
  afterBarrier,
  scanAssignment,
  scanIf,
  scanTry,
  scanVariableDeclaration,
  statementExpr,
};

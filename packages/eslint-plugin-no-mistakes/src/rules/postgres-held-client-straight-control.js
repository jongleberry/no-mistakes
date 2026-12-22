"use strict";

const {
  holdByName,
  identName,
  isFactoryCall,
  isPoolNew,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const {
  factoryHoldsOnly,
  matchCheckoutHelperCall,
  matchFactoryCall,
  unionFactoryHolds,
} = require("./postgres-held-client-straight-factory");
const { scanExpr } = require("./postgres-held-client-straight-expr");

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
  return scanList(list, pools, ctx, base, exits);
}

function scanTry(stmt, pools, ctx, base, outerExits, scanList) {
  const tryExits = { throws: [], returns: [] };
  const tried = scanList(stmt.block.body, pools, ctx, base, tryExits);
  let after = tried.fellThrough ? tried.holds : [];
  let fellThrough = tried.fellThrough;
  let abruptReturns = unionFactoryHolds([], tryExits.returns);
  let abruptThrows = [];
  if (stmt.handler) {
    const caughtBase = unionFactoryHolds([], tryExits.throws);
    const catchExits = { throws: [], returns: [] };
    const caught = scanList(stmt.handler.body.body, pools, ctx, caughtBase, catchExits);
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
    const fin = scanList(stmt.finalizer.body, pools, ctx, finBase, outerExits);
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

function scanVariableDeclaration(stmt, holds, localPools, ctx, scopeId, exits, scanNested) {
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
      isFactoryCall(declarator.init, ctx.imports, ctx.locals, ctx.env, ctx.context)
    ) {
      localPools.set(name, true);
    } else if (localPools.has(identName(declarator.init))) {
      localPools.set(name, true);
    }
    const factory = matchFactoryCall(declarator.init, ctx.imports, ctx.env, ctx.context);
    if (factory) {
      current.push({ name, pool: null, id: ctx.nextId(), factory, scopeId: scoped ? scopeId : 0 });
      continue;
    }
    const helperCheckout = matchCheckoutHelperCall(
      declarator.init,
      localPools,
      ctx.imports,
      ctx.locals,
      ctx.env,
      ctx.context,
      ctx.external,
    );
    if (helperCheckout) {
      current.push({ name, pool: helperCheckout.pool, id: ctx.nextId() });
      continue;
    }
    const pool = require("./postgres-held-client-straight-facts").connectPoolName(
      declarator.init,
      localPools,
    );
    const alias = holdByName(current, identName(declarator.init));
    if (pool) current.push({ name, pool, id: ctx.nextId() });
    else if (alias) current.push({ ...alias, name });
  }
  return current;
}

function scanAssignment(stmt, holds, localPools, ctx) {
  const expr = unwrap(stmt.type === "ExpressionStatement" ? stmt.expression : null);
  if (expr?.type !== "AssignmentExpression") return null;
  const assigned = identName(expr.left);
  if (!assigned) return null;
  for (let index = holds.length - 1; index >= 0; index -= 1) {
    if (holds[index].name === assigned) holds.splice(index, 1);
  }
  localPools.delete(assigned);
  if (expr.operator === "=") {
    const factory = matchFactoryCall(expr.right, ctx.imports, ctx.env, ctx.context);
    if (factory) holds.push({ name: assigned, pool: null, id: ctx.nextId(), factory, scopeId: 0 });
    const helperCheckout =
      !factory &&
      matchCheckoutHelperCall(
        expr.right,
        localPools,
        ctx.imports,
        ctx.locals,
        ctx.env,
        ctx.context,
        ctx.external,
      );
    if (helperCheckout) holds.push({ name: assigned, pool: helperCheckout.pool, id: ctx.nextId() });
  }
  return assigned;
}

const BARRIER = new Set([
  "BlockStatement",
  "IfStatement",
  "SwitchStatement",
  "TryStatement",
  "WhileStatement",
  "DoWhileStatement",
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "LabeledStatement",
  "WithStatement",
]);

function hasFactoryFlow(holds, ctx) {
  return (
    holds.some((h) => h.factory || h.isTx) ||
    (holds.length === 0 &&
      (ctx.env.transactionFactories?.length > 0 || ctx.env.transactionHelpers?.size > 0))
  );
}

function stripScoped(list, scopeId) {
  for (let i = list.length - 1; i >= 0; i -= 1) {
    if (list[i].scopeId === scopeId) list.splice(i, 1);
  }
}

module.exports = {
  BARRIER,
  hasFactoryFlow,
  scanAssignment,
  scanIf,
  scanTry,
  scanVariableDeclaration,
  stripScoped,
};

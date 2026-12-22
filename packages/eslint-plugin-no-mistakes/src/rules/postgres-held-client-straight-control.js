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

function scanIf(stmt, localPools, ctx, holds, throwOut, scanList, scanNested) {
  if (throwOut) throwOut.push(...factoryHoldsOnly(holds));
  scanExpr(stmt.test, holds, localPools, ctx);
  scanNested(stmt.test, localPools, ctx);
  const base = factoryHoldsOnly(holds);
  const yes = scanBranch(stmt.consequent, localPools, ctx, base, throwOut, scanList);
  const no = stmt.alternate
    ? scanBranch(stmt.alternate, localPools, ctx, base, throwOut, scanList)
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

function scanBranch(node, pools, ctx, base, throwOut, scanList) {
  const list = node.type === "BlockStatement" ? node.body : [node];
  return scanList(list, pools, ctx, base, throwOut);
}

function scanTry(stmt, pools, ctx, base, outerThrow, scanList) {
  const thrown = [];
  const tried = scanList(stmt.block.body, pools, ctx, base, thrown);
  let after = tried.fellThrough ? tried.holds : [];
  let fellThrough = tried.fellThrough;
  if (stmt.handler) {
    const caughtBase = unionFactoryHolds([], thrown);
    const caught = scanList(stmt.handler.body.body, pools, ctx, caughtBase, outerThrow);
    if (caught.fellThrough) {
      after = fellThrough ? unionFactoryHolds(after, caught.holds) : caught.holds;
      fellThrough = true;
    }
  } else if (outerThrow) {
    outerThrow.push(...thrown);
  }
  if (stmt.finalizer) {
    const fin = scanList(stmt.finalizer.body, pools, ctx, after, outerThrow);
    return { holds: fin.holds, fellThrough: fellThrough && fin.fellThrough };
  }
  return { holds: after, fellThrough };
}

function scanVariableDeclaration(stmt, holds, localPools, ctx, scopeId, throwOut, scanNested) {
  let current = holds;
  const binding =
    stmt.kind === "const" ||
    stmt.kind === "let" ||
    stmt.kind === "using" ||
    stmt.kind === "await using";
  const scoped = stmt.kind === "using" || stmt.kind === "await using";
  for (const declarator of stmt.declarations) {
    if (throwOut && declarator.init) throwOut.push(...factoryHoldsOnly(current));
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

module.exports = { scanAssignment, scanIf, scanTry, scanVariableDeclaration };

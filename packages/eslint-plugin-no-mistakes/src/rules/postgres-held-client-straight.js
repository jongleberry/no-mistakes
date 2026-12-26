"use strict";

const { bindingVariable } = require("./postgres-held-client-configured-callee");
const {
  collectImports,
  collectLocals,
  dropHold,
  releaseName,
} = require("./postgres-held-client-straight-facts");
const {
  dropHoldIds,
  factoryHoldsOnly,
  matchingEndIds,
} = require("./postgres-held-client-straight-factory");
const {
  afterBarrier,
  scanAssignment,
  scanIf,
  scanTry,
  scanVariableDeclaration,
  statementExpr,
} = require("./postgres-held-client-straight-control");
const { collectLocalExternalFns } = require("./postgres-held-client-straight-helpers");
const {
  BARRIER,
  hasFactoryFlow,
  scanExpr,
  stripScoped,
} = require("./postgres-held-client-straight-expr");

function straightHits(ast, env, external, context) {
  const imports = collectImports(ast, context);
  const locals = collectLocals(ast);
  let nextId = 1;
  const ctx = {
    imports,
    locals,
    env,
    external,
    hits: [],
    context,
    scannedFns: new WeakSet(),
    nextId: () => nextId++,
    scanTxCallback(tx, pools) {
      if (ctx.scannedFns.has(tx.fn)) return;
      ctx.scannedFns.add(tx.fn);
      const variable = bindingVariable(tx.clientParam, ctx.context);
      scanFunction(tx.fn, pools, ctx, [
        { name: tx.clientName, pool: tx.pool, id: ctx.nextId(), isTx: true, variable },
      ]);
    },
  };
  ctx.localExternalFns = external ? collectLocalExternalFns(ast, ctx) : null;
  scanList(ast.body ?? [], new Map(), ctx, []);
  return ctx.hits;
}

function scanList(statements, pools, ctx, initialHolds, exits, txOnly = false) {
  const localPools = new Map(pools);
  let holds = initialHolds.map((hold) => ({ ...hold }));
  const scopeId = ctx.nextId();
  let fellThrough = true;
  for (const statement of statements) {
    const stmt = statement.type === "ExportNamedDeclaration" ? statement.declaration : statement;
    if (!stmt) continue;
    if (!fellThrough) {
      if (stmt.type === "FunctionDeclaration") scanFunction(stmt, localPools, ctx, []);
      else if (stmt.type === "ClassDeclaration" || stmt.type === "ClassExpression") {
        scanClass(stmt, localPools, ctx);
      }
      continue;
    }
    if (stmt.type === "FunctionDeclaration") {
      scanFunction(stmt, localPools, ctx, []);
      continue;
    }
    if (stmt.type === "ClassDeclaration" || stmt.type === "ClassExpression") {
      holds = factoryHoldsOnly(holds);
      scanClass(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "ExportDefaultDeclaration" && stmt.declaration?.type) {
      scanNested(stmt.declaration, localPools, ctx);
      continue;
    }
    if (stmt.type === "BlockStatement") {
      const inner = scanList(stmt.body, localPools, ctx, factoryHoldsOnly(holds), exits, txOnly);
      holds = inner.fellThrough ? inner.holds : [];
      if (!inner.fellThrough) fellThrough = false;
      continue;
    }
    if (
      (stmt.type === "IfStatement" || stmt.type === "TryStatement") &&
      hasFactoryFlow(holds, ctx)
    ) {
      const res =
        stmt.type === "IfStatement"
          ? scanIf(stmt, localPools, ctx, holds, exits, scanList, scanNested)
          : scanTry(stmt, localPools, ctx, factoryHoldsOnly(holds), exits, scanList);
      holds = res.fellThrough ? res.holds : [];
      if (!res.fellThrough) fellThrough = false;
      continue;
    }
    if (BARRIER.has(stmt.type)) {
      holds = afterBarrier(stmt, holds, ctx);
      scanNested(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "VariableDeclaration") {
      holds = scanVariableDeclaration(
        stmt,
        holds,
        localPools,
        ctx,
        scopeId,
        exits,
        scanNested,
        txOnly,
      );
      continue;
    }
    const ended = matchingEndIds(stmt, holds, ctx);
    if (ended) {
      if (exits && ended.isHelper) exits.throws.push(...factoryHoldsOnly(holds));
      for (const arg of ended.args) scanExpr(arg, holds, localPools, ctx);
      scanNested(stmt, localPools, ctx);
      dropHoldIds(holds, ended.ids);
      continue;
    }
    const released = releaseName(stmt);
    if (released) {
      dropHold(holds, released);
      continue;
    }
    if (exits) exits.throws.push(...factoryHoldsOnly(holds));
    if (scanExpr(statementExpr(stmt), holds, localPools, ctx)) holds = factoryHoldsOnly(holds);
    scanAssignment(stmt, holds, localPools, ctx, txOnly);
    scanNested(stmt, localPools, ctx);
    if (stmt.type === "ReturnStatement" || stmt.type === "ThrowStatement") {
      if (exits) {
        const target = stmt.type === "ReturnStatement" ? exits.returns : exits.throws;
        target.push(...factoryHoldsOnly(holds));
      }
      holds = [];
      fellThrough = false;
    }
  }
  const surviving = holds.filter((hold) => hold.scopeId !== scopeId);
  if (exits) {
    stripScoped(exits.throws, scopeId);
    stripScoped(exits.returns, scopeId);
  }
  return { holds: surviving, fellThrough };
}

function scanFunction(fn, pools, ctx, initialHolds) {
  if (!fn.body) return;
  const visiblePools = new Map(pools);
  for (const variable of ctx.context.sourceCode.getScope(fn).variables) {
    visiblePools.delete(variable.name);
  }
  const list =
    fn.body.type === "BlockStatement"
      ? fn.body.body
      : [{ type: "ExpressionStatement", expression: fn.body }];
  scanList(list, visiblePools, ctx, initialHolds);
}

const FN_TYPES = new Set(["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"]);

function scanClass(node, pools, ctx) {
  for (const item of node.body?.body ?? []) {
    if (FN_TYPES.has(item.value?.type)) scanFunction(item.value, pools, ctx, []);
  }
}

function scanNested(node, pools, ctx) {
  const visit = (value) => {
    if (!value || typeof value !== "object") return;
    if (FN_TYPES.has(value.type)) {
      if (!ctx.scannedFns.has(value)) scanFunction(value, pools, ctx, []);
      return;
    }
    if (value.type === "ClassDeclaration" || value.type === "ClassExpression") {
      scanClass(value, pools, ctx);
      return;
    }
    for (const key of Object.keys(value)) {
      if (key === "parent" || key === "loc" || key === "range") continue;
      const child = value[key];
      if (Array.isArray(child)) child.forEach(visit);
      else if (child?.type) visit(child);
    }
  };
  visit(node);
}

module.exports = { straightHits };

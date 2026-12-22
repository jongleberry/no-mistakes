"use strict";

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
  scanAssignment,
  scanIf,
  scanTry,
  scanVariableDeclaration,
} = require("./postgres-held-client-straight-control");
const { collectLocalExternalFns } = require("./postgres-held-client-straight-helpers");
const { scanExpr } = require("./postgres-held-client-straight-expr");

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
      scanFunction(tx.fn, pools, ctx, [
        { name: tx.clientName, pool: tx.pool, id: ctx.nextId(), isTx: true },
      ]);
    },
  };
  ctx.localExternalFns = external ? collectLocalExternalFns(ast, ctx) : null;
  scanList(ast.body ?? [], new Map(), ctx, []);
  return ctx.hits;
}

function hasFactoryFlow(holds, ctx) {
  return (
    holds.some((h) => h.factory || h.isTx) ||
    (holds.length === 0 &&
      (ctx.env.transactionFactories?.length > 0 || ctx.env.transactionHelpers?.size > 0))
  );
}

function scanList(statements, pools, ctx, initialHolds, throwOut) {
  const localPools = new Map(pools);
  let holds = initialHolds.map((hold) => ({ ...hold }));
  const scopeId = ctx.nextId();
  let fellThrough = true;
  for (const statement of statements) {
    const stmt = statement.type === "ExportNamedDeclaration" ? statement.declaration : statement;
    if (!stmt) continue;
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
      const inner = scanList(stmt.body, localPools, ctx, factoryHoldsOnly(holds), throwOut);
      holds = inner.holds;
      if (!inner.fellThrough) {
        fellThrough = false;
        break;
      }
      continue;
    }
    if (
      (stmt.type === "IfStatement" || stmt.type === "TryStatement") &&
      hasFactoryFlow(holds, ctx)
    ) {
      const res =
        stmt.type === "IfStatement"
          ? scanIf(stmt, localPools, ctx, holds, throwOut, scanList, scanNested)
          : scanTry(stmt, localPools, ctx, factoryHoldsOnly(holds), throwOut, scanList);
      holds = res.holds;
      if (!res.fellThrough) {
        fellThrough = false;
        break;
      }
      continue;
    }
    if (BARRIER.has(stmt.type)) {
      holds = [];
      scanNested(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "VariableDeclaration") {
      holds = scanVariableDeclaration(stmt, holds, localPools, ctx, scopeId, throwOut, scanNested);
      continue;
    }
    const ended = matchingEndIds(stmt, holds);
    if (ended) {
      for (const arg of ended.call.arguments ?? []) scanExpr(arg, holds, localPools, ctx);
      dropHoldIds(holds, ended.ids);
      continue;
    }
    const released = releaseName(stmt);
    if (released) {
      dropHold(holds, released);
      continue;
    }
    if (throwOut) throwOut.push(...factoryHoldsOnly(holds));
    if (scanExpr(statementExpr(stmt), holds, localPools, ctx)) holds = factoryHoldsOnly(holds);
    scanAssignment(stmt, holds, localPools, ctx);
    scanNested(stmt, localPools, ctx);
    if (stmt.type === "ReturnStatement" || stmt.type === "ThrowStatement") {
      if (stmt.type === "ThrowStatement" && throwOut) throwOut.push(...factoryHoldsOnly(holds));
      fellThrough = false;
      break;
    }
  }
  const surviving = holds.filter((hold) => hold.scopeId !== scopeId);
  if (throwOut) {
    for (let i = throwOut.length - 1; i >= 0; i -= 1) {
      if (throwOut[i].scopeId === scopeId) throwOut.splice(i, 1);
    }
  }
  return { holds: surviving, fellThrough };
}

function statementExpr(stmt) {
  if (stmt.type === "ExpressionStatement") return stmt.expression;
  return stmt.type === "ReturnStatement" || stmt.type === "ThrowStatement" ? stmt.argument : null;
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

function scanClass(node, pools, ctx) {
  for (const item of node.body?.body ?? []) {
    if (
      item.value?.type === "FunctionExpression" ||
      item.value?.type === "ArrowFunctionExpression"
    ) {
      scanFunction(item.value, pools, ctx, []);
    }
  }
}

function scanNested(node, pools, ctx) {
  const visit = (value) => {
    if (!value || typeof value !== "object") return;
    if (
      value.type === "FunctionDeclaration" ||
      value.type === "FunctionExpression" ||
      value.type === "ArrowFunctionExpression"
    ) {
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

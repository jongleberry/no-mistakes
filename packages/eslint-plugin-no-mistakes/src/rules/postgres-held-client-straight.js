"use strict";

const {
  collectImports,
  collectLocals,
  connectPoolName,
  dropHold,
  holdByName,
  identName,
  isFactoryCall,
  isPoolNew,
  releaseName,
  unwrap,
} = require("./postgres-held-client-straight-facts");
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
  const hits = [];
  scanList(ast.body ?? [], new Map(), { imports, locals, env, external, hits, context });
  return hits;
}

function scanList(statements, pools, ctx) {
  const localPools = new Map(pools);
  let holds = [];
  let nextHold = 1;
  for (const statement of statements) {
    const stmt = statement.type === "ExportNamedDeclaration" ? statement.declaration : statement;
    if (!stmt) continue;
    if (stmt.type === "FunctionDeclaration") {
      scanFunction(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "ClassDeclaration" || stmt.type === "ClassExpression") {
      holds = [];
      scanClass(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "ExportDefaultDeclaration" && stmt.declaration?.type) {
      scanNested(stmt.declaration, localPools, ctx);
      continue;
    }
    if (BARRIER.has(stmt.type)) {
      holds = [];
      scanNested(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "VariableDeclaration") {
      const binding =
        stmt.kind === "const" ||
        stmt.kind === "let" ||
        stmt.kind === "using" ||
        stmt.kind === "await using";
      for (const declarator of stmt.declarations) {
        const uncertain = scanExpr(declarator.init, holds, localPools, ctx);
        if (uncertain) holds = [];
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
        const pool = connectPoolName(declarator.init, localPools);
        const alias = holdByName(holds, identName(declarator.init));
        if (pool) holds.push({ name, pool, id: nextHold++ });
        else if (alias) holds.push({ name, pool: alias.pool, id: alias.id });
      }
      continue;
    }
    const released = releaseName(stmt);
    if (released) {
      dropHold(holds, released);
      continue;
    }
    const assigned = assignmentName(stmt);
    if (scanExpr(statementExpr(stmt), holds, localPools, ctx)) holds = [];
    if (assigned) {
      for (let index = holds.length - 1; index >= 0; index -= 1) {
        if (holds[index].name === assigned) holds.splice(index, 1);
      }
      localPools.delete(assigned);
    }
    scanNested(stmt, localPools, ctx);
  }
}

function statementExpr(stmt) {
  if (stmt.type === "ExpressionStatement") return stmt.expression;
  if (stmt.type === "ReturnStatement") return stmt.argument;
  if (stmt.type === "ThrowStatement") return stmt.argument;
  return null;
}

function assignmentName(stmt) {
  const expr = unwrap(stmt.type === "ExpressionStatement" ? stmt.expression : null);
  if (expr?.type !== "AssignmentExpression") return null;
  return identName(expr.left);
}

function scanFunction(fn, pools, ctx) {
  const body = fn.body;
  if (!body) return;
  const visiblePools = new Map(pools);
  for (const variable of ctx.context.sourceCode.getScope(fn).variables) {
    visiblePools.delete(variable.name);
  }
  if (body.type === "BlockStatement") scanList(body.body, visiblePools, ctx);
  else scanList([{ type: "ExpressionStatement", expression: body }], visiblePools, ctx);
}

function scanClass(node, pools, ctx) {
  for (const item of node.body?.body ?? []) {
    if (
      item.value &&
      (item.value.type === "FunctionExpression" || item.value.type === "ArrowFunctionExpression")
    ) {
      scanFunction(item.value, pools, ctx);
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
      scanFunction(value, pools, ctx);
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
      else if (child && child.type) visit(child);
    }
  };
  visit(node);
}

module.exports = { straightHits };

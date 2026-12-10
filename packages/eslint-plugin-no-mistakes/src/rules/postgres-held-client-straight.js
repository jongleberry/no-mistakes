"use strict";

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

function unwrap(node) {
  let current = node;
  while (
    current &&
    (current.type === "TSAsExpression" ||
      current.type === "TSTypeAssertion" ||
      current.type === "TSSatisfiesExpression" ||
      current.type === "TSNonNullExpression" ||
      current.type === "ChainExpression" ||
      current.type === "ParenthesizedExpression")
  ) {
    current = current.expression;
  }
  return current;
}

function identName(node) {
  const value = unwrap(node);
  return value && value.type === "Identifier" ? value.name : null;
}

function propName(member) {
  if (!member || member.type !== "MemberExpression" || member.optional) return null;
  if (!member.computed && member.property.type === "Identifier") return member.property.name;
  if (
    member.computed &&
    member.property.type === "Literal" &&
    typeof member.property.value === "string"
  ) {
    return member.property.value;
  }
  return null;
}

function isPoolNew(node, pools, imports, env) {
  const value = unwrap(node);
  if (!value || value.type !== "NewExpression") return false;
  const callee = unwrap(value.callee);
  if (callee?.type === "Identifier") {
    const binding = imports.get(callee.name);
    return Boolean(binding && env.pgModules.has(binding.source) && binding.imported === "Pool");
  }
  if (callee?.type === "MemberExpression" && propName(callee) === "Pool") {
    const object = identName(callee.object);
    const binding = object && imports.get(object);
    return Boolean(
      binding &&
        env.pgModules.has(binding.source) &&
        (binding.kind === "namespace" || binding.kind === "default"),
    );
  }
  return false;
}

function isFactoryCall(node, imports, locals, env) {
  const value = unwrap(node);
  if (!value || value.type !== "CallExpression") return false;
  const name = identName(value.callee);
  if (!name || !env.poolFactories.has(name) || locals.has(name)) return false;
  const binding = imports.get(name);
  return !binding || !env.pgModules.has(binding.source);
}

function connectPoolName(node, pools) {
  const value = unwrap(node);
  if (!value || value.type !== "AwaitExpression") return null;
  const call = unwrap(value.argument);
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const callee = unwrap(call.callee);
  const pool = identName(callee?.object);
  return propName(callee) === "connect" && pools.has(pool) ? pool : null;
}

function releaseName(node) {
  const value = unwrap(node);
  const expr =
    value?.type === "ExpressionStatement"
      ? unwrap(value.expression)
      : value?.type === "AwaitExpression"
        ? unwrap(value.argument)
        : value;
  const call = expr?.type === "AwaitExpression" ? unwrap(expr.argument) : expr;
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const callee = unwrap(call.callee);
  if (propName(callee) !== "release") return null;
  return identName(callee.object);
}

function collectImports(ast) {
  const imports = new Map();
  for (const stmt of ast.body ?? []) {
    if (stmt.type !== "ImportDeclaration" || !stmt.source) continue;
    const source = stmt.source.value;
    for (const spec of stmt.specifiers ?? []) {
      if (spec.type === "ImportSpecifier") {
        imports.set(spec.local.name, {
          source,
          imported: spec.imported.name || spec.imported.value,
          kind: "named",
        });
      } else if (spec.type === "ImportDefaultSpecifier") {
        imports.set(spec.local.name, { source, imported: "default", kind: "default" });
      } else if (spec.type === "ImportNamespaceSpecifier") {
        imports.set(spec.local.name, { source, imported: "*", kind: "namespace" });
      }
    }
  }
  return imports;
}

function collectLocals(ast) {
  const locals = new Set();
  const visit = (node) => {
    if (!node || typeof node !== "object") return;
    if (node.type === "FunctionDeclaration" && node.id) locals.add(node.id.name);
    if (node.type === "ClassDeclaration" && node.id) locals.add(node.id.name);
    if (
      node.type === "VariableDeclarator" &&
      node.id?.type === "Identifier" &&
      (node.init?.type === "FunctionExpression" || node.init?.type === "ArrowFunctionExpression")
    ) {
      locals.add(node.id.name);
    }
    for (const key of Object.keys(node)) {
      if (key === "parent" || key === "loc" || key === "range") continue;
      const child = node[key];
      if (Array.isArray(child)) child.forEach(visit);
      else if (child && typeof child === "object" && child.type) visit(child);
    }
  };
  visit(ast);
  return locals;
}

function straightHits(ast, env, external) {
  const imports = collectImports(ast);
  const locals = collectLocals(ast);
  const hits = [];
  scanList(ast.body ?? [], new Map(), { imports, locals, env, external, hits });
  return hits;
}

function scanList(statements, pools, ctx) {
  const localPools = new Map(pools);
  let holds = [];
  let nextHold = 1;
  for (const stmt of statements) {
    if (stmt.type === "FunctionDeclaration") {
      scanFunction(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "ClassDeclaration" || stmt.type === "ClassExpression") {
      holds = [];
      scanClass(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "ExportNamedDeclaration" && stmt.declaration) {
      scanList([stmt.declaration], localPools, ctx);
      continue;
    }
    if (stmt.type === "ExportDefaultDeclaration" && stmt.declaration?.type) {
      if (stmt.declaration.type === "FunctionDeclaration") scanFunction(stmt.declaration, localPools, ctx);
      continue;
    }
    if (BARRIER.has(stmt.type)) {
      holds = [];
      scanNested(stmt, localPools, ctx);
      continue;
    }
    if (stmt.type === "VariableDeclaration") {
      const binding = stmt.kind === "const" || stmt.kind === "let" || stmt.kind === "using" || stmt.kind === "await using";
      for (const declarator of stmt.declarations) {
        const uncertain = scanExpr(declarator.init, holds, localPools, ctx);
        if (uncertain) holds = [];
        const name = identName(declarator.id);
        if (!binding || !name) continue;
        if (isPoolNew(declarator.init, localPools, ctx.imports, ctx.env) || isFactoryCall(declarator.init, ctx.imports, ctx.locals, ctx.env)) {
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
  if (body.type === "BlockStatement") scanList(body.body, pools, ctx);
  else scanList([{ type: "ExpressionStatement", expression: body }], pools, ctx);
}

function scanClass(node, pools, ctx) {
  for (const item of node.body?.body ?? []) {
    if (item.value && (item.value.type === "FunctionExpression" || item.value.type === "ArrowFunctionExpression")) {
      scanFunction(item.value, pools, ctx);
    }
  }
}

function scanNested(node, pools, ctx) {
  const visit = (value) => {
    if (!value || typeof value !== "object") return;
    if (value.type === "FunctionDeclaration" || value.type === "FunctionExpression" || value.type === "ArrowFunctionExpression") {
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

function scanExpr(node, holds, pools, ctx) {
  let uncertain = false;
  const walk = (value, awaitDepth) => {
    const current = unwrap(value);
    if (!current || uncertain) return;
    if (current.type === "ConditionalExpression" || current.type === "LogicalExpression") {
      uncertain = true;
      return;
    }
    if (current.type === "AwaitExpression") {
      walk(current.argument, awaitDepth + 1);
      return;
    }
    if (current.type === "CallExpression") {
      for (const arg of current.arguments ?? []) walk(arg, awaitDepth);
      const released = releaseName(current);
      if (released) dropHold(holds, released);
      if (!released && !knownCall(current, holds, pools, ctx, awaitDepth)) uncertain = true;
      return;
    }
    if (
      current.type === "FunctionExpression" ||
      current.type === "ArrowFunctionExpression" ||
      current.type === "FunctionDeclaration" ||
      current.type === "ClassDeclaration" ||
      current.type === "ClassExpression"
    ) {
      return;
    }
    for (const key of Object.keys(current)) {
      if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation") continue;
      const child = current[key];
      if (Array.isArray(child)) child.forEach((item) => walk(item, awaitDepth));
      else if (child && child.type) walk(child, awaitDepth);
    }
  };
  walk(node, 0);
  return uncertain;
}

function holdByName(holds, name) {
  return name ? holds.find((hold) => hold.name === name) : undefined;
}

function dropHold(holds, name) {
  const hold = holdByName(holds, name);
  if (!hold) return;
  for (let index = holds.length - 1; index >= 0; index -= 1) {
    if (holds[index].id === hold.id) holds.splice(index, 1);
  }
}

function knownCall(call, holds, pools, ctx, awaitDepth) {
  const callee = unwrap(call.callee);
  const member = propName(callee);
  const object = identName(callee?.object);
  const heldPool = object && holds.find((hold) => hold.pool === object);
  if ((member === "query" || member === "connect") && pools.has(object)) {
    if (!ctx.external && heldPool) ctx.hits.push({ node: call, client: heldPool.name, name: member });
    return true;
  }
  if (member && holdByName(holds, object)) return true;
  const called = identName(callee);
  if (!ctx.external && called && ctx.env.checkoutHelpers.has(called)) {
    const passed = (call.arguments ?? []).map((arg) => identName(arg)).find((name) => pools.has(name));
    const held = passed && holds.find((hold) => hold.pool === passed);
    if (held) ctx.hits.push({ node: call, client: held.name, name: called });
    return true;
  }
  if (ctx.external && awaitDepth > 0 && holds.length && externalCall(call, callee, ctx)) {
    ctx.hits.push({ node: call, client: holds[0].name, name: called || member || "call" });
    return true;
  }
  return false;
}

function externalCall(call, callee, ctx) {
  if (call.optional) return false;
  const name = identName(callee);
  if (name === "fetch" && !ctx.imports.has("fetch") && !ctx.locals.has("fetch")) return true;
  if (callee?.type === "MemberExpression" && propName(callee) === "fetch" && identName(callee.object) === "globalThis" && !ctx.locals.has("globalThis") && !ctx.imports.has("globalThis")) {
    return true;
  }
  if (name && ctx.env.allowReceivers.has(name)) return false;
  const binding = name && ctx.imports.get(name);
  if (binding && ctx.env.externalModules.has(binding.source)) return true;
  if (callee?.type === "MemberExpression") {
    const object = identName(callee.object);
    if (object && ctx.env.allowReceivers.has(object)) return false;
    const objectBinding = object && ctx.imports.get(object);
    if (objectBinding && ctx.env.externalModules.has(objectBinding.source)) return true;
  }
  return false;
}

module.exports = { straightHits };

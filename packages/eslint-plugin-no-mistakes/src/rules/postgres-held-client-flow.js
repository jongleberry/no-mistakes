"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { calleeName, classify, connectCheckout, writtenBesides } = require("./postgres-held-client-classify");

function normal(map) {
  return { map, mode: "normal" };
}

function stopped(map, mode) {
  return { map, mode };
}

function unionMaps(states) {
  const map = new Map();
  for (const state of states) {
    if (!state) continue;
    for (const [key, value] of state.map) map.set(key, value);
  }
  return map;
}

function unionNormal(states, fallback) {
  const live = states.filter((state) => state?.mode === "normal");
  if (live.length === 0) return stopped(unionMaps(states.length ? states : [fallback]), "return");
  return normal(unionMaps(live));
}

function paramId(param) {
  if (param?.type === "TSParameterProperty") return paramId(param.parameter);
  if (param?.type === "Identifier") return param;
  if (param?.type === "AssignmentPattern" && param.left?.type === "Identifier") return param.left;
  return null;
}

function asFunction(node, context, env) {
  const expression = unwrapExpression(node);
  if (isFunction(expression)) return expression;
  if (expression?.type !== "Identifier") return null;
  const kind = classify(expression, context, env, new Set());
  return kind.kind === "local-function" ? kind.fn : null;
}

function issuingPool(args, callbackNode, context, env) {
  let key = null;
  for (const arg of args ?? []) {
    if (!arg || arg === callbackNode || isFunction(unwrapExpression(arg))) continue;
    const kind = classify(arg, context, env, new Set());
    if (kind.kind !== "pool") continue;
    const next = kind.key ?? kind.variable;
    if (key && key !== next) return null;
    key = next;
  }
  return key;
}

function transactionCallback(call, context, env) {
  if (env.transactionHelpers.size === 0) return null;
  const name = calleeName(call.callee);
  if (!name || !env.transactionHelpers.has(name)) return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const param = paramId(fn.params?.[0]);
  const poolKey = issuingPool(call.arguments, argument, context, env);
  return {
    argument,
    fn,
    hold: { poolKey, unknownPool: poolKey == null, name: param?.name ?? "tx" },
    param,
  };
}

function connectCallback(call, context, env) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "connect") return null;
  let argument = null;
  let fn = null;
  for (const arg of call.arguments ?? []) {
    const found = asFunction(arg, context, env);
    if (found) {
      argument = arg;
      fn = found;
    }
  }
  if (!fn) return null;
  const receiver = classify(callee.object, context, env, new Set());
  if (receiver.kind !== "pool" && receiver.kind !== "unknown") return null;
  const client = paramId(fn.params?.[1]);
  const release = paramId(fn.params?.[2]);
  return {
    argument,
    fn,
    hold: {
      poolKey: receiver.kind === "pool" ? (receiver.key ?? receiver.variable) : null,
      unknownPool: receiver.kind !== "pool",
      name: client?.name ?? "client",
      releaseName: release,
    },
    param: client,
  };
}

function addHold(held, special, context) {
  const map = new Map(held.map);
  const variable = special.param ? resolveVariable(special.param, context) : null;
  const releaseVariable = special.hold.releaseName
    ? resolveVariable(special.hold.releaseName, context)
    : null;
  map.set(variable ?? special.fn, {
    name: special.hold.name,
    poolKey: special.hold.poolKey,
    releaseVariable,
    unknownPool: special.hold.unknownPool,
  });
  return normal(map);
}

function without(held, key) {
  if (!held.map.has(key)) return held;
  const map = new Map(held.map);
  map.delete(key);
  return { map, mode: held.mode };
}

function releaseKey(call, held, context) {
  const callee = unwrapExpression(call.callee);
  if (callee?.type === "Identifier") {
    const variable = resolveVariable(callee, context);
    for (const [key, info] of held.map) {
      if (info.releaseVariable && info.releaseVariable === variable) return key;
    }
    return null;
  }
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "release") return null;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return null;
  const variable = resolveVariable(object, context);
  return variable && held.map.has(variable) ? variable : null;
}

function bindClient(id, init, held, context, env) {
  if (id?.type !== "Identifier") return held;
  const checkout = connectCheckout(init, context, env);
  if (!checkout) return held;
  const variable = resolveVariable(id, context);
  if (!variable || writtenBesides(variable, id)) return held;
  const map = new Map(held.map);
  map.set(variable, {
    name: id.name,
    poolKey: checkout.poolKey,
    unknownPool: checkout.unknownPool,
  });
  return normal(map);
}

function judge(call, held, state) {
  if (held.map.size === 0 || held.mode !== "normal") return;
  const previous = state.env.held;
  state.env.held = held.map;
  try {
    state.onCall(call, held.map);
  } finally {
    state.env.held = previous;
  }
}

function execFunction(fn, held, state) {
  if (!isFunction(fn) || state.stack.has(fn)) return;
  if (held.map.size === 0 && state.seen.has(fn)) return;
  if (held.map.size === 0) state.seen.add(fn);
  state.stack.add(fn);
  try {
    if (fn.body?.type === "BlockStatement") execList(fn.body.body, held, state);
    else if (fn.body) execExpression(fn.body, held, state);
  } finally {
    state.stack.delete(fn);
  }
}

function execClass(node, state) {
  for (const member of node.body?.body ?? []) {
    if (!member) continue;
    if (isFunction(member.value)) execFunction(member.value, normal(new Map()), state);
    if (member.type === "PropertyDefinition" && member.value) {
      execExpression(member.value, normal(new Map()), state);
    }
    if (member.type === "StaticBlock") execList(member.body, normal(new Map()), state);
  }
}

function execCall(node, held, state) {
  const special = transactionCallback(node, state.context, state.env) ?? connectCallback(node, state.context, state.env);
  let current = execExpression(node.callee, held, state);
  for (const arg of node.arguments ?? []) {
    if (!arg || current.mode !== "normal") continue;
    if (special && (arg === special.argument || asFunction(arg, state.context, state.env) === special.fn)) {
      continue;
    }
    current = execExpression(arg, current, state);
  }
  if (current.mode !== "normal") return current;
  judge(node, current, state);
  const released = releaseKey(node, current, state.context);
  if (released) current = without(current, released);
  if (special) execFunction(special.fn, addHold(current, special, state.context), state);
  return current;
}

function execExpression(node, held, state) {
  const current = unwrapExpression(node);
  if (!current || held.mode !== "normal") return held;
  if (isFunction(current)) {
    execFunction(current, normal(new Map()), state);
    return held;
  }
  switch (current.type) {
    case "CallExpression":
      return execCall(current, held, state);
    case "AssignmentExpression": {
      if (current.operator !== "=") {
        execExpression(current.left, held, state);
        execExpression(current.right, held, state);
        return held;
      }
      const next = execExpression(current.right, held, state);
      const left = unwrapExpression(current.left);
      return next.mode === "normal" ? bindClient(left, current.right, next, state.context, state.env) : next;
    }
    case "SequenceExpression":
      return (current.expressions ?? []).reduce(
        (flow, expression) => execExpression(expression, flow, state),
        held,
      );
    case "AwaitExpression":
    case "YieldExpression":
    case "UnaryExpression":
    case "UpdateExpression":
      return execExpression(current.argument, held, state);
    case "LogicalExpression":
    case "BinaryExpression":
      execExpression(current.left, held, state);
      execExpression(current.right, held, state);
      return held;
    case "ConditionalExpression":
      execExpression(current.test, held, state);
      execExpression(current.consequent, held, state);
      execExpression(current.alternate, held, state);
      return held;
    case "ArrayExpression":
      return (current.elements ?? []).reduce(
        (flow, element) => (element ? execExpression(element, flow, state) : flow),
        held,
      );
    case "ObjectExpression":
      return (current.properties ?? []).reduce((flow, property) => {
        if (!property || flow.mode !== "normal") return flow;
        if (property.type === "SpreadElement") return execExpression(property.argument, flow, state);
        const key = property.computed ? execExpression(property.key, flow, state) : flow;
        return property.value ? execExpression(property.value, key, state) : key;
      }, held);
    case "NewExpression":
    case "TaggedTemplateExpression":
      return walkNode(current, held, state, current.type === "NewExpression" ? ["callee", "arguments"] : ["tag", "quasi"]);
    case "TemplateLiteral":
      return (current.expressions ?? []).reduce(
        (flow, expression) => execExpression(expression, flow, state),
        held,
      );
    case "MemberExpression": {
      const object = execExpression(current.object, held, state);
      return current.computed ? execExpression(current.property, object, state) : object;
    }
    case "ClassExpression":
      execClass(current, state);
      return held;
    case "Identifier":
    case "Literal":
    case "ThisExpression":
    case "Super":
    case "MetaProperty":
      return held;
    default:
      return walkNode(current, held, state);
  }
}

function walkNode(node, held, state, onlyKeys) {
  let current = held;
  const keys = onlyKeys ?? state.context.sourceCode?.visitorKeys?.[node.type] ?? [];
  for (const key of keys) {
    const value = node[key];
    const children = Array.isArray(value) ? value : value ? [value] : [];
    for (const child of children) {
      if (!child?.type || current.mode !== "normal") continue;
      current = execExpression(child, current, state);
    }
  }
  return current;
}

function execList(statements, held, state) {
  let current = held;
  for (const statement of statements ?? []) {
    if (!statement || current.mode !== "normal") break;
    current = execStatement(statement, current, state);
  }
  return current;
}

function execLoop(statement, held, state) {
  let entry = held;
  if (statement.init) {
    entry =
      statement.init.type === "VariableDeclaration"
        ? execStatement(statement.init, entry, state)
        : execExpression(statement.init, entry, state);
  }
  if (entry.mode !== "normal") return entry;
  if (statement.type === "DoWhileStatement") {
    const body = execStatement(statement.body, entry, state);
    if (statement.test) execExpression(statement.test, body.mode === "normal" ? body : entry, state);
    return normal(unionMaps([entry, body]));
  }
  if (statement.test) entry = execExpression(statement.test, entry, state);
  if (statement.right) entry = execExpression(statement.right, entry, state);
  if (entry.mode !== "normal") return entry;
  const body = execStatement(statement.body, entry, state);
  if (statement.update && body.mode === "normal") execExpression(statement.update, body, state);
  // A loop can exit without running a `release()` that sits in its body.
  return normal(unionMaps([entry, body]));
}

function execTry(statement, held, state) {
  const afterTry = execStatement(statement.block, held, state);
  const paths = [];
  if (afterTry.mode === "normal") paths.push(afterTry);
  if (statement.handler?.body) {
    const afterCatch = execStatement(statement.handler.body, held, state);
    if (afterCatch.mode === "normal") paths.push(afterCatch);
  }
  if (!statement.finalizer) return unionNormal(paths, held);
  // A throw inside `try` can skip a `release()` that is not in `finally`.
  const finallyEntry = normal(unionMaps([held, afterTry, ...paths]));
  const afterFinally = execStatement(statement.finalizer, finallyEntry, state);
  if (afterFinally.mode !== "normal") return afterFinally;
  if (paths.length === 0) return stopped(afterFinally.map, "return");
  return normal(afterFinally.map);
}

function execSwitch(statement, held, state) {
  const entry = execExpression(statement.discriminant, held, state);
  if (entry.mode !== "normal") return entry;
  const exits = [];
  let falling = entry;
  let open = false;
  for (const item of statement.cases ?? []) {
    if (!item) continue;
    if (!open) falling = entry;
    open = true;
    if (item.test) falling = execExpression(item.test, falling, state);
    falling = execList(item.consequent, falling, state);
    if (falling.mode === "break") {
      exits.push(normal(falling.map));
      open = false;
    } else if (falling.mode !== "normal") {
      exits.push(falling);
      open = false;
    }
  }
  if (open) exits.push(falling);
  if (!(statement.cases ?? []).some((item) => item && !item.test)) exits.push(entry);
  return unionNormal(exits, entry);
}

function execStatement(statement, held, state) {
  if (!statement || held.mode !== "normal") return held;
  switch (statement.type) {
    case "BlockStatement":
      return execList(statement.body, held, state);
    case "ExpressionStatement":
      return execExpression(statement.expression, held, state);
    case "VariableDeclaration": {
      let current = held;
      for (const declarator of statement.declarations ?? []) {
        if (!declarator || current.mode !== "normal") continue;
        if (declarator.init) current = execExpression(declarator.init, current, state);
        if (current.mode === "normal") {
          current = bindClient(declarator.id, declarator.init, current, state.context, state.env);
        }
      }
      return current;
    }
    case "FunctionDeclaration":
      execFunction(statement, normal(new Map()), state);
      return held;
    case "ClassDeclaration":
      execClass(statement, state);
      return held;
    case "ReturnStatement":
    case "ThrowStatement":
      if (statement.argument) execExpression(statement.argument, held, state);
      return stopped(held.map, "return");
    case "BreakStatement":
      return stopped(held.map, "break");
    case "ContinueStatement":
      return stopped(held.map, "continue");
    case "IfStatement": {
      const tested = execExpression(statement.test, held, state);
      if (tested.mode !== "normal") return tested;
      const yes = execStatement(statement.consequent, tested, state);
      const no = statement.alternate ? execStatement(statement.alternate, tested, state) : tested;
      return unionNormal([yes, no], tested);
    }
    case "TryStatement":
      return execTry(statement, held, state);
    case "SwitchStatement":
      return execSwitch(statement, held, state);
    case "WhileStatement":
    case "DoWhileStatement":
    case "ForStatement":
    case "ForInStatement":
    case "ForOfStatement":
      return execLoop(statement, held, state);
    case "LabeledStatement":
      return execStatement(statement.body, held, state);
    case "ExportNamedDeclaration":
    case "ExportDefaultDeclaration":
      return statement.declaration ? execStatement(statement.declaration, held, state) : held;
    case "ImportDeclaration":
    case "EmptyStatement":
    case "DebuggerStatement":
      return held;
    case "WithStatement": {
      const body = execStatement(statement.body, held, state);
      return normal(unionMaps([held, body]));
    }
    default:
      return held;
  }
}

function analyzeHeldClients(program, context, env, onCall) {
  const state = { context, env, onCall, seen: new Set(), stack: new Set() };
  execList(program?.body, normal(new Map()), state);
}

module.exports = { analyzeHeldClients };

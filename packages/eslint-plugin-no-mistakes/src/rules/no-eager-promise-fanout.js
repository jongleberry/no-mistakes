"use strict";

const { policy, list, text, key, unwrap, globalName } = require("./local-policy");

function isFunction(node) {
  return (
    node.type === "FunctionDeclaration" ||
    node.type === "FunctionExpression" ||
    node.type === "ArrowFunctionExpression"
  );
}

function functionName(context, node) {
  const parent = node.parent;
  if (parent.type === "VariableDeclarator") return parent.id.name;
  if (["Property", "MethodDefinition", "PropertyDefinition"].includes(parent.type))
    return key(context, parent);
  return node.id?.name;
}

function method(context, node, names) {
  if (node.type !== "CallExpression") return null;
  const callee = unwrap(node.callee);
  return callee.type === "MemberExpression" && names.includes(key(context, callee)) ? callee : null;
}

function* argumentsOf(items) {
  for (const item of items) {
    if (item?.type !== "SpreadElement") {
      yield unwrap(item);
      continue;
    }
    const value = unwrap(item.argument);
    if (value.type !== "ArrayExpression") {
      yield item;
      return;
    }
    yield* argumentsOf(value.elements);
  }
}

function usesDefault(context, items, index) {
  for (const item of argumentsOf(items)) {
    if (item?.type === "SpreadElement") return false;
    if (index-- === 0)
      return (
        !item ||
        globalName(context, item, "undefined") ||
        (item.type === "UnaryExpression" && item.operator === "void")
      );
  }
  return true;
}

function outerExpression(fn) {
  let target = fn;
  while (unwrap(target.parent) === fn) target = target.parent;
  return target;
}

function invocationOf(context, fn) {
  const target = outerExpression(fn);
  const parent = target.parent;
  if (parent.type === "TaggedTemplateExpression" && parent.tag === target)
    return { call: parent, items: [parent.quasi, ...parent.quasi.expressions] };
  if (parent.type === "CallExpression" && parent.callee === target)
    return { call: parent, items: parent.arguments };
  const call = parent.parent;
  if (parent.object !== target || method(context, call, ["call", "apply"]) !== parent) return null;
  // Expand before dropping the receiver, which can itself come from a spread.
  const [receiver, ...rest] = argumentsOf(call.arguments);
  if (receiver?.type === "SpreadElement") return { call, items: null };
  if (key(context, parent) === "call") return { call, items: rest };
  const array = rest[0];
  if (
    !array ||
    (array.type === "UnaryExpression" && array.operator === "void") ||
    globalName(context, array, "undefined") ||
    (array.type === "Literal" && array.value === null)
  )
    return { call, items: [] };
  return { call, items: array.type === "ArrayExpression" ? array.elements : null };
}

function aggregateArgument(context, child, combinators) {
  const parent = child.parent;
  const member = method(context, parent, combinators);
  return (
    member &&
    parent.arguments.includes(child) &&
    globalName(context, unwrap(member.object), "Promise")
  );
}

function enclosingFunction(node) {
  let current = node;
  while (current && !isFunction(current)) current = current.parent;
  return current;
}

// `const tasks = items.map(run)` whose own function passes `tasks` or `[...tasks]` to an aggregate.
function storedForAggregate(context, child, combinators) {
  const { parent } = child;
  if (
    parent.type !== "VariableDeclarator" ||
    parent.id.type !== "Identifier" ||
    parent.parent.kind !== "const"
  )
    return false;
  const [variable] = context.sourceCode.getDeclaredVariables(parent);
  return variable.references.some(({ identifier }) => {
    if (enclosingFunction(identifier) !== enclosingFunction(parent)) return false;
    const value = outerExpression(identifier);
    const spread = value.parent.type === "SpreadElement" ? value.parent.parent : null;
    const list = spread?.type === "ArrayExpression" ? outerExpression(spread) : value;
    return aggregateArgument(context, list, combinators);
  });
}

// Only follow expressions that can return this iterator unchanged.
function iteratorResult(call) {
  let value = outerExpression(call);
  for (;;) {
    const parent = value.parent;
    switch (parent.type) {
      case "ConditionalExpression":
        if (parent.test === value) return value;
        break;
      case "SequenceExpression":
        if (parent.expressions.at(-1) !== value) return value;
        break;
      case "LogicalExpression":
        // Iterator objects are truthy, so && always selects its right operand.
        if (parent.operator === "&&" && parent.left === value) return value;
        break;
      case "AssignmentExpression":
        if (!["=", "&&=", "||=", "??="].includes(parent.operator)) return value;
        break;
      default:
        return value;
    }
    value = outerExpression(parent);
  }
}

function executes(context, fn, child, aggregate, methods, combinators) {
  const invocation = invocationOf(context, fn);
  if (!invocation) {
    if (
      fn.generator ||
      fn.parent.type === "MethodDefinition" ||
      (fn.parent.type === "Property" && fn.parent.value === fn)
    )
      return false;
    if (aggregate && !functionName(context, fn)) return true;
    return method(context, fn.parent, methods) && fn.parent.arguments[0] === fn;
  }
  const { call, items } = invocation;
  if (child.type === "AssignmentPattern")
    return items && usesDefault(context, items, fn.params.indexOf(child));
  if (!fn.generator) return true;
  if (fn.async) return false;
  const iterator = iteratorResult(call);
  const consumer = iterator.parent;
  const from = method(context, consumer, ["from"]);
  return (
    (consumer.type === "SpreadElement" && consumer.parent.type !== "ObjectExpression") ||
    (consumer.arguments?.[0] === iterator && aggregateArgument(context, iterator, combinators)) ||
    (from &&
      consumer.arguments[0] === iterator &&
      globalName(context, unwrap(from.object), "Array"))
  );
}

module.exports = policy(
  "no-eager-promise-fanout",
  "Await each item in a serial loop.",
  { functions: list(text), combinators: list(text), methods: list(text) },
  ["functions"],
  (context, options, report) => {
    const methods = options.methods ?? ["map", "flatMap", "forEach"];
    const combinators = options.combinators ?? ["all", "allSettled", "any", "race"];
    return {
      CallExpression(node) {
        if (!method(context, node, methods)) return;
        let aggregate = false;
        let child = node;
        for (let parent = node.parent; parent; child = parent, parent = parent.parent) {
          if (isFunction(parent)) {
            if (options.functions.includes(functionName(context, parent))) {
              if (aggregate) report(node);
              return;
            }
            if (!executes(context, parent, child, aggregate, methods, combinators)) return;
          }
          if (parent.type === "PropertyDefinition" && !parent.static && parent.value === child) {
            const owner = outerExpression(parent.parent.parent);
            if (owner.parent.type !== "NewExpression" || owner.parent.callee !== owner) return;
          }
          if (
            aggregateArgument(context, child, combinators) ||
            (unwrap(child) === node && storedForAggregate(context, child, combinators))
          )
            aggregate = true;
        }
      },
    };
  },
);

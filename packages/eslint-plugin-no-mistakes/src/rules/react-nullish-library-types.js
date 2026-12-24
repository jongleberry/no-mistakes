"use strict";

const { resolveVariable } = require("./async-target-bindings");
const { importFact } = require("./import-resolution");
const { enclosingTypeParameter, nearestDeclarations } = require("./react-nullish-declarations");
const { isOpen, typeArgumentsOf } = require("./react-nullish-substitutions");
const { rootShadowsImport, typeAnnotation } = require("../react-node-type-query");

const COMPONENT_TYPES = new Set(["FC", "FunctionComponent"]);
// The type argument that holds the props of a wrapped component.
const PROPS_ARGUMENT = new Map([
  ["forwardRef", 1],
  ["memo", 0],
]);
const SAME_PROPS = new Set(["Partial", "Readonly", "Required"]);

// The name of a type reference or of an `extends` entry, as `Name` or `Root.Name`.
function reference(node) {
  const name = node?.typeName ?? node?.expression;
  if (name?.type === "Identifier") return { root: name, member: null };
  const root = name?.left ?? name?.object;
  const member = name?.right ?? name?.property;
  return root?.type === "Identifier" && member?.type === "Identifier" && !name.computed
    ? { root, member: member.name }
    : null;
}

function reactTypeName(node, facts) {
  const named = reference(node);
  if (!named || rootShadowsImport(named.root, facts)) return null;
  const { root, member } = named;
  if (!member) return facts.reactTypeNames?.get(root.name) ?? null;
  if (!facts.reactNodeNames.has(`${root.name}.ReactNode`)) return null;
  // Without a declaration this is the global `React` namespace.
  const declared = resolveVariable(root, facts.context)?.defs.length;
  return !declared || importFact(root, facts.context)?.module === "react" ? member : null;
}

function isGlobalType(node, facts) {
  const named = reference(node);
  return (
    named?.member === null &&
    SAME_PROPS.has(named.root.name) &&
    !resolveVariable(named.root, facts.context)?.defs.length
  );
}

const NO_PROPS = { props: new Set(), unresolved: new Set(), declared: new Set() };

function withChildren(own) {
  if (isOpen(own) || own.declared?.has("children")) return own;
  return {
    props: new Set([...(own.props ?? []), "children"]),
    unresolved: own.unresolved,
    declared: new Set([...(own.declared ?? []), "children"]),
  };
}

function isPlainImport(node, facts) {
  const named = typeArgumentsOf(node).length === 0 ? reference(node) : null;
  const variable = named ? resolveVariable(named.root, facts.context) : null;
  return variable?.defs[0]?.type === "ImportBinding";
}

// Props of `Readonly<T>`, `Partial<T>`, `Required<T>` and React's `PropsWithChildren<T>`.
function libraryProps(node, facts, classify) {
  const [argument] = typeArgumentsOf(node);
  if (isGlobalType(node, facts)) return argument ? classify(argument) : null;
  if (reactTypeName(node, facts) !== "PropsWithChildren") return null;
  const empty = !argument || argument.type === "TSUnknownKeyword";
  return withChildren(empty ? NO_PROPS : classify(argument));
}

// Props of a type that no declaration in an enclosing scope names.
function externalProps(node, name, facts, classify) {
  const known = facts.libraryTypes && libraryProps(node, facts, classify);
  if (known) return known;
  return {
    props: (name && facts.objectProps.get(name)) || null,
    unresolved: (name && facts.unresolvedObjectProps?.get(name)) || null,
    open: !isPlainImport(node, facts),
  };
}

// The props type that the declaration around a component gives its unannotated first parameter.
function contextualPropsType(param, facts) {
  const fn = param.parent;
  const parent = fn?.params?.[0] === param ? fn.parent : null;
  if (parent?.type === "VariableDeclarator") {
    const type = typeAnnotation(parent.id);
    const name = type?.typeName?.name;
    const own =
      name && (nearestDeclarations(type, name) || enclosingTypeParameter(type, name, null));
    return !own && COMPONENT_TYPES.has(reactTypeName(type, facts))
      ? typeArgumentsOf(type)[0]
      : null;
  }
  if (parent?.type !== "CallExpression" || parent.arguments[0] !== fn) return null;
  const types = typeArgumentsOf(parent);
  if (types.length === 0) return null;
  const fact = importFact(parent.callee, facts.context);
  if (fact?.module !== "react" || fact.typeOnly || fact.nested) return null;
  return types[PROPS_ARGUMENT.get(fact.imported)] ?? null;
}

function parameterType(param, target, facts) {
  const written = typeAnnotation(param) || typeAnnotation(target);
  return written || (facts.libraryTypes ? contextualPropsType(param, facts) : null);
}

module.exports = { externalProps, parameterType };

"use strict";

const WRAPPERS = new Set([
  "ParenthesizedExpression",
  "TSNonNullExpression",
  "TSAsExpression",
  "TSSatisfiesExpression",
  "TSTypeAssertion",
  "TSInstantiationExpression",
  "ChainExpression",
  "TypeCastExpression",
]);
const NAME_SLOTS = {
  ExportAllDeclaration: "exported",
  MemberExpression: "property",
  Property: "key",
  MethodDefinition: "key",
  PropertyDefinition: "key",
  AccessorProperty: "key",
  TSAbstractAccessorProperty: "key",
  TSAbstractMethodDefinition: "key",
  TSAbstractPropertyDefinition: "key",
  ImportAttribute: "key",
  FunctionDeclaration: "id",
  FunctionExpression: "id",
  TSDeclareFunction: "id",
  TSEmptyBodyFunctionExpression: "id",
  ClassDeclaration: "id",
  ClassExpression: "id",
  VariableDeclarator: "id",
  LabeledStatement: "label",
  BreakStatement: "label",
  ContinueStatement: "label",
  TSInterfaceDeclaration: "id",
  TSTypeAliasDeclaration: "id",
  TSEnumDeclaration: "id",
  TSImportEqualsDeclaration: "id",
  TSModuleDeclaration: "id",
  TSNamespaceExportDeclaration: "id",
  TSPropertySignature: "key",
  TSMethodSignature: "key",
  TSTypeParameter: "name",
  TSMappedType: "key",
  TSNamedTupleMember: "label",
};
const BINDING_PARENTS =
  /^(ArrayPattern|RestElement|Import.*Specifier|ExportSpecifier|CatchClause)$/;

function invoked(node) {
  let current = node;
  for (;;) {
    const parent = current.parent;
    if (WRAPPERS.has(parent.type)) {
      current = parent;
    } else if (parent.type === "SequenceExpression" && parent.expressions.at(-1) === current) {
      current = parent;
    } else {
      return parent.callee === current;
    }
  }
}

function assignmentTarget(node) {
  const parent = node.parent;
  if (
    WRAPPERS.has(parent.type) ||
    parent.type === "ArrayPattern" ||
    parent.type === "RestElement" ||
    parent.type === "ObjectPattern"
  ) {
    return parent;
  }
  if (parent.type === "AssignmentPattern" && parent.left === node) return parent;
  if (
    parent.type === "Property" &&
    parent.value === node &&
    parent.parent.type === "ObjectPattern"
  ) {
    return parent;
  }
  return null;
}

function isWriteTarget(node) {
  let current = node;
  let enclosing = assignmentTarget(current);
  while (enclosing) {
    current = enclosing;
    enclosing = assignmentTarget(current);
  }
  const parent = current.parent;
  if (parent.type === "VariableDeclarator") return parent.id === current;
  if (parent.type === "AssignmentExpression") return parent.left === current;
  if (parent.type === "ForInStatement") return parent.left === current;
  if (parent.type === "ForOfStatement") return parent.left === current;
  return false;
}

function isTypePosition(node) {
  if (node.parent.type === "TSTypePredicate") return true;
  let current = node;
  while (current.parent?.type === "TSQualifiedName") current = current.parent;
  const parent = current.parent;
  if (parent?.type === "TSModuleDeclaration" && parent.id === current) return true;
  return (
    parent.type === "TSTypeReference" ||
    parent.type === "TSInterfaceHeritage" ||
    parent.type === "TSClassImplements" ||
    parent.type === "TSImportType"
  );
}

function isReference(node) {
  const parent = node.parent;
  const statement = parent.parent;
  if (
    parent.type === "ExportSpecifier" &&
    parent.local === node &&
    statement?.type === "ExportNamedDeclaration" &&
    !statement.source &&
    statement.exportKind !== "type" &&
    parent.exportKind !== "type"
  )
    return true;
  if (BINDING_PARENTS.test(parent.type)) return false;
  if (parent.type === "TSEnumMember" && parent.id === node) return false;
  if (parent.type === "TSIndexSignature" && parent.parameters.includes(node)) return false;
  if (parent[NAME_SLOTS[parent.type]] === node && !parent.computed) return false;
  if (parent.params?.includes(node)) return false;
  if (parent.type === "AssignmentPattern" && parent.left === node) return false;
  if (isTypePosition(node)) return false;
  if (parent.type === "Property" && parent.parent.type === "ObjectPattern") {
    return parent.computed && parent.key === node;
  }
  return true;
}

module.exports = { NAME_SLOTS, invoked, isReference, isTypePosition, isWriteTarget };

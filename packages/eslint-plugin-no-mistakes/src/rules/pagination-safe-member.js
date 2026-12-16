"use strict";

const { memberPropertyName, stableVariable } = require("./async-target-bindings");
const { propertyName } = require("./ast-property-name");
const { listStatements, runsBeforeInList, statementList } = require("./pagination-statement-lists");

function ownDataProperty(object, name) {
  let found = false;
  for (const property of object.properties) {
    if (property.type !== "Property" || propertyName(property.key) !== name) continue;
    if (property.kind !== "init") return false;
    found = true;
  }
  return found;
}

function memberTarget(member) {
  let target = member;
  while (target.parent?.type === "ChainExpression") target = target.parent;
  return target;
}

function directMemberWrite(member) {
  const target = memberTarget(member);
  const parent = target.parent;
  return (
    (parent?.type === "AssignmentExpression" && parent.left === target) ||
    (parent?.type === "UpdateExpression" && parent.argument === target) ||
    (parent?.type === "UnaryExpression" &&
      parent.operator === "delete" &&
      parent.argument === target)
  );
}

function directReceiverEscape(member) {
  const target = memberTarget(member);
  const parent = target.parent;
  return (
    (parent?.type === "CallExpression" && parent.callee === target) ||
    (parent?.type === "TaggedTemplateExpression" && parent.tag === target)
  );
}

// A root object used only as the object of a member access does not itself escape. Direct
// writes to that first member can replace or redefine the property, so those uses are unsafe.
function readOnlyObjectUse(identifier) {
  const member = identifier.parent;
  return (
    member?.type === "MemberExpression" &&
    member.object === identifier &&
    !directMemberWrite(member) &&
    !directReceiverEscape(member)
  );
}

function objectReferencesReadOnly(variable) {
  return variable.references.every(
    (reference) => reference.init || readOnlyObjectUse(reference.identifier),
  );
}

function simpleObjectLiteral(object) {
  return (
    object?.type === "ObjectExpression" &&
    object.properties.every(
      (property) => property.type === "Property" && property.kind === "init" && !property.computed,
    )
  );
}

function enclosingFunction(node) {
  for (let current = node.parent; current; current = current.parent) {
    if (/Function/.test(current.type)) return current;
    if (current.type === "Program") return null;
  }
  return null;
}

function directFunctionCreation(functionNode, list) {
  let current = functionNode;
  while (current.parent && current.parent !== list) {
    if (/Function/.test(current.parent.type)) return null;
    current = current.parent;
  }
  return current.parent === list ? current : null;
}

// A function expression cannot run before it is created. When the object initializer and
// that creation are in the same list, an earlier initializer has therefore run before any
// read inside the function. Hoisted declarations do not have that ordering guarantee.
function initializationRunsBeforeRead(declaration, read) {
  const list = statementList(declaration.parent);
  if (list === null) return false;
  const statements = listStatements(list);
  if (!statements.includes(declaration)) return false;
  if (runsBeforeInList(declaration, read, list)) return true;
  const boundary = enclosingFunction(read);
  if (boundary === null || boundary.type === "FunctionDeclaration") return false;
  const creation = directFunctionCreation(boundary, list);
  return creation !== null && statements.indexOf(declaration) < statements.indexOf(creation);
}

// Reading an own data property from a non-null object literal cannot throw. For a local
// object, that holds only while the object never escapes and its properties are never written.
function safeDataPropertyRead(node, context) {
  if (!context || node.computed) return false;
  const name = memberPropertyName(node);
  if (name === null) return false;
  let object = node.object;
  let variable = null;
  if (object.type === "Identifier") {
    variable = stableVariable(object, context);
    if (
      variable === null ||
      variable.defs[0].parent?.kind !== "const" ||
      variable.defs[0].node?.id?.type !== "Identifier"
    ) {
      return false;
    }
    if (!initializationRunsBeforeRead(variable.defs[0].node.parent, node)) return false;
    object = variable.defs[0].node.init;
  }
  if (!simpleObjectLiteral(object) || !ownDataProperty(object, name)) return false;
  return variable === null || objectReferencesReadOnly(variable);
}

module.exports = { safeDataPropertyRead };

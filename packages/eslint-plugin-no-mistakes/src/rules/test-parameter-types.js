"use strict";

const { variableFor } = require("./playwright-static-call-alias");
const { memberName } = require("./test-message-expect");

function parameterType(variable) {
  if (variable?.defs.length !== 1) return;
  const [def] = variable.defs;
  if (def.type !== "Parameter" || !def.node.params.includes(def.name)) return;
  if (variable.references.some((ref) => ref.isWrite() && !ref.init)) return;
  return def.name.typeAnnotation?.typeAnnotation;
}

function importedType(type, name, context, modules) {
  if (type?.type !== "TSTypeReference" || type.typeName.type !== "Identifier") return false;
  const binding = variableFor(type.typeName, context);
  if (binding?.defs.length !== 1) return false;
  const [def] = binding.defs;
  return (
    def.type === "ImportBinding" &&
    def.node.type === "ImportSpecifier" &&
    def.node.imported.name === name &&
    modules.has(def.parent.source.value)
  );
}

function locatorParameter(variable, context, modules) {
  return importedType(parameterType(variable), "Locator", context, modules);
}

// A parameter follows the Locator rule. A declared variable keeps its annotated type through later
// writes, which is how `let page: Page` is filled in from a hook.
function typedPage(variable, context, modules) {
  if (variable?.defs.length !== 1) return false;
  const [def] = variable.defs;
  const type =
    def.type === "Variable" ? def.name.typeAnnotation?.typeAnnotation : parameterType(variable);
  return importedType(type, "Page", context, modules);
}

function promiseMethod(callee, context) {
  const name = memberName(callee);
  if (!name || callee.object.type !== "Identifier") return false;
  const type = parameterType(variableFor(callee.object, context));
  if (type?.type !== "TSTypeLiteral") return false;
  const matches = type.members.filter(
    (item) => item.computed || (item.key?.name ?? item.key?.value) === name,
  );
  if (matches.length !== 1 || matches[0].computed || matches[0].type !== "TSMethodSignature")
    return false;
  const result = matches[0].returnType?.typeAnnotation;
  if (result?.type !== "TSTypeReference" || result.typeName.name !== "Promise") return false;
  return !variableFor(result.typeName, context)?.defs.length;
}

module.exports = { locatorParameter, promiseMethod, typedPage };

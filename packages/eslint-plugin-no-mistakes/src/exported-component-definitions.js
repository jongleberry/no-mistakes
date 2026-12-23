"use strict";

const { functionFromExpression, wrappedComponentName } = require("./component-functions");

function collectTopLevelDefinition(statement, definitions, opts, aliases, exported) {
  if (statement.type === "FunctionDeclaration" && statement.id) {
    definitions.set(statement.id.name, { name: statement.id.name, fn: statement });
    return;
  }
  if (statement.type !== "VariableDeclaration") {
    return;
  }
  for (const declaration of statement.declarations) {
    if (declaration.id.type !== "Identifier") {
      continue;
    }
    // In `memo(Inner, areEqual)` the component is the name, not the comparison function.
    const target = wrappedComponentName(declaration.init, opts);
    if (target) {
      if (declaration.parent?.kind === "const")
        aliases.push({ name: declaration.id.name, target, exported });
      continue;
    }
    const fn = functionFromExpression(declaration.init, opts);
    if (fn) definitions.set(declaration.id.name, { name: declaration.id.name, fn });
  }
}

module.exports = { collectTopLevelDefinition };

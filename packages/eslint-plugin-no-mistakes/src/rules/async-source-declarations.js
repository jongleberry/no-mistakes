"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { collectPatternNames } = require("./ast-pattern-names");
const {
  resolveVariable,
  stableConstInitializer,
  staticImportSource,
} = require("./async-target-bindings");
const { literalString } = require("./module-mock-helpers");

function valueDefs(variable, valueOnly) {
  return valueOnly
    ? variable.defs.filter((def) => def.node?.type !== "TSDeclareFunction")
    : variable.defs;
}

function stableVariable(variable, valueOnly) {
  return (
    variable &&
    valueDefs(variable, valueOnly).length === 1 &&
    !variable.references.some((ref) => ref.isWrite() && !ref.init)
  );
}

// Follow bounded static declarations. Missing source, cycles, and changing bindings
// cannot establish the identity of a configured target or dependency type.
function createDeclarations(sources) {
  function exportIndex(source) {
    if (source.exportIndex) return source.exportIndex;
    const names = new Map();
    const stars = [];
    function add(name, match) {
      if (!names.has(name)) names.set(name, []);
      names.get(name).push(match);
    }
    for (const statement of source.ast.body) {
      if (statement.type === "ExportDefaultDeclaration") {
        const decl = unwrapExpression(statement.declaration);
        if (decl?.type === "FunctionDeclaration" && decl.id) add("default", { local: decl.id });
        else if (isFunction(decl)) add("default", { fn: decl });
        else if (decl?.type === "Identifier") add("default", { local: decl });
        else add("default", { unsupported: true });
        continue;
      }
      if (statement.type === "ExportAllDeclaration") {
        if (!statement.exported) {
          stars.push({
            specifier: statement.source.value,
            typeOnly: statement.exportKind === "type",
          });
        }
        continue;
      }
      if (statement.type !== "ExportNamedDeclaration") continue;
      const typeOnly = statement.exportKind === "type";
      const declaration = statement.declaration;
      if (declaration?.type === "VariableDeclaration") {
        for (const item of declaration.declarations) {
          if (item.id.type === "Identifier") add(item.id.name, { local: item.id, typeOnly });
          else {
            for (const name of collectPatternNames(item.id)) {
              add(name, { unsupported: true, typeOnly });
            }
          }
        }
      } else if (declaration?.id?.name) {
        add(declaration.id.name, {
          local: declaration.id,
          typeOnly,
          overload: declaration.type === "TSDeclareFunction",
        });
      }
      for (const item of statement.specifiers) {
        add(item.exported.name ?? item.exported.value, {
          local: item.local,
          source: statement.source,
          typeOnly: typeOnly || item.exportKind === "type",
        });
      }
    }
    const index = { names, stars };
    source.exportIndex = index;
    return index;
  }

  function exported(
    filename,
    name,
    seen = new Set(),
    budget = { remaining: 128 },
    valueOnly = false,
  ) {
    const key = `${filename}:${name}`;
    if (budget.remaining-- <= 0 || seen.size >= 32 || seen.has(key)) return false;
    seen = new Set(seen).add(key);
    const source = sources.load(filename);
    if (!source) return false;
    const { names, stars } = exportIndex(source);
    let matches = names.get(name) || [];
    if (valueOnly) {
      matches = matches.filter((match) => !match.typeOnly);
      if (matches.some((match) => !match.overload)) {
        matches = matches.filter((match) => !match.overload);
      }
    }
    if (matches.length > 1) return false;
    if (!matches.length) {
      if (name === "default") return null;
      const found = new Map();
      for (const star of stars) {
        if (valueOnly && star.typeOnly) continue;
        // Bound resolution work too, including cached or unresolved branches.
        if (budget.remaining <= 0) return false;
        const target = sources.resolve(star.specifier, filename);
        const candidate = target ? exported(target, name, seen, budget, valueOnly) : false;
        // An unreadable branch may also export this name; absence is not proof.
        if (candidate === false) return false;
        if (candidate) found.set(candidate.node, candidate);
      }
      return found.size > 1 ? false : [...found.values()][0] || null;
    }
    const match = matches[0];
    if (match.unsupported || (valueOnly && match.overload)) return false;
    if (match.fn) {
      return { node: match.fn, context: source.context, id: null, kind: "FunctionExpression" };
    }
    if (match.source) {
      const target = sources.resolve(match.source.value, filename);
      return target
        ? exported(target, match.local.name ?? match.local.value, seen, budget, valueOnly)
        : false;
    }
    return declaration(match.local, source.context, seen, valueOnly) || false;
  }

  function imported(id, context, valueOnly = false) {
    // Both callers validate the identifier before resolving this import.
    const variable = resolveVariable(id, context);
    if (!stableVariable(variable, valueOnly)) return null;
    const def = valueDefs(variable, valueOnly)[0];
    if (def.type !== "ImportBinding") return null;
    const source = valueOnly ? staticImportSource(def) : def.parent.source?.value;
    if (!source) return null;
    if (def.node.type === "ImportSpecifier") {
      return { source, name: def.node.imported.name ?? def.node.imported.value };
    }
    if (valueOnly && def.node.type === "ImportDefaultSpecifier") {
      return { source, name: "default" };
    }
    return null;
  }

  function declaration(id, context, seen = new Set(), valueOnly = false) {
    if (id?.type !== "Identifier" || seen.size >= 32) return null;
    const variable = resolveVariable(id, context);
    if (!stableVariable(variable, valueOnly) || seen.has(variable)) return null;
    const def = valueDefs(variable, valueOnly)[0];
    const importInfo = imported(id, context, valueOnly);
    if (importInfo) {
      const target = sources.resolve(importInfo.source, context.filename);
      return (
        target &&
        exported(target, importInfo.name, new Set(seen).add(variable), undefined, valueOnly)
      );
    }
    return { node: def.node, context, id, kind: def.type };
  }

  function resolveCallableEntry(resolved, seen, valueOnly) {
    if (!resolved || seen.has(resolved.node) || seen.size >= 32) return null;
    const { node, context: owner } = resolved;
    if (isFunction(node) && resolved.kind === "FunctionExpression") return resolved;
    // A parameter definition also points at its enclosing function, not a callee implementation.
    if (["FunctionDeclaration", "TSDeclareFunction"].includes(node.type)) {
      return resolved.kind === "FunctionName" && (!valueOnly || node.type === "FunctionDeclaration")
        ? resolved
        : null;
    }
    if (node.type !== "VariableDeclarator") return null;
    const init = unwrapExpression(stableConstInitializer(resolved.id, owner, new Set()));
    if (["ArrowFunctionExpression", "FunctionExpression"].includes(init?.type)) {
      return { ...resolved, node: init };
    }
    return callable(init, owner, new Set(seen).add(node), valueOnly);
  }

  function namespaceMember(member, context, seen) {
    const object = unwrapExpression(member.object);
    if (object?.type !== "Identifier") return null;
    const key =
      !member.computed && member.property.type === "Identifier"
        ? member.property.name
        : literalString(member.property);
    if (key === null) return null;
    const variable = resolveVariable(object, context);
    if (!stableVariable(variable, true)) return null;
    const def = valueDefs(variable, true)[0];
    if (def.type !== "ImportBinding" || def.node.type !== "ImportNamespaceSpecifier") return null;
    const source = staticImportSource(def);
    const target = source && sources.resolve(source, context.filename);
    const resolved = target && exported(target, key, seen, undefined, true);
    return resolveCallableEntry(resolved, seen, true);
  }

  function callable(node, context, seen = new Set(), valueOnly = false) {
    node = unwrapExpression(node);
    if (valueOnly && node?.type === "MemberExpression") {
      return namespaceMember(node, context, seen);
    }
    return resolveCallableEntry(declaration(node, context, seen, valueOnly), seen, valueOnly);
  }

  return { declaration, imported, callable };
}

module.exports = { createDeclarations };

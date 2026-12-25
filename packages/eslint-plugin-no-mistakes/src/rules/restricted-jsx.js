"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { unwrapExpression } = require("./async-ast");
const { requirePatterns } = require("./async-patterns");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { rememberFinding } = require("./restricted-api-usage-strict");
const { intrinsicName, resolveJsxImport } = require("./restricted-jsx-imports");
const { schema, validateOptions } = require("./restricted-jsx-schema");

const UNREADABLE = Symbol("unreadable");
const NON_EMPTY_CHILD_TYPES = new Set(["JSXElement", "JSXFragment", "JSXSpreadChild"]);

function hasJsxChildren(openingElement) {
  const element = openingElement.parent;
  if (element?.type !== "JSXElement" || !Array.isArray(element.children)) return false;
  for (const child of element.children) {
    if (child.type === "JSXText") {
      if (
        child.value.length > 0 &&
        (!/[\r\n]/.test(child.value) || child.value.trim().length > 0)
      ) {
        return true;
      }
      continue;
    }
    if (child.type === "JSXExpressionContainer") {
      if (child.expression?.type !== "JSXEmptyExpression") return true;
      continue;
    }
    if (NON_EMPTY_CHILD_TYPES.has(child.type)) return true;
  }
  return false;
}

function attributeLiteralValue(attribute) {
  if (attribute.value === null) return true;
  if (attribute.value.type === "Literal") return attribute.value.value;
  if (attribute.value.type !== "JSXExpressionContainer") return UNREADABLE;
  const expr = unwrapExpression(attribute.value.expression);
  if (!expr || expr.type === "JSXEmptyExpression") return UNREADABLE;
  if (expr.type === "Literal") {
    if (expr.regex || typeof expr.value === "bigint") return UNREADABLE;
    return expr.value;
  }
  if (expr.type === "TemplateLiteral" && expr.expressions.length === 0) {
    const cooked = expr.quasis[0]?.value?.cooked;
    return cooked == null ? UNREADABLE : cooked;
  }
  if (expr.type === "UnaryExpression" && (expr.operator === "-" || expr.operator === "+")) {
    const inner = unwrapExpression(expr.argument);
    if (inner?.type === "Literal" && typeof inner.value === "number") {
      return expr.operator === "-" ? -inner.value : +inner.value;
    }
  }
  return UNREADABLE;
}

function effectiveAttribute(attributes, name) {
  let state = "absent";
  let last = null;
  for (const attribute of attributes) {
    if (attribute.type === "JSXSpreadAttribute") {
      state = "spread";
      last = null;
      continue;
    }
    if (
      attribute.type === "JSXAttribute" &&
      attribute.name.type === "JSXIdentifier" &&
      attribute.name.name === name
    ) {
      state = "explicit";
      last = attribute;
    }
  }
  return { state, last };
}

function isUndefinedAttribute(attribute, sourceCode) {
  if (attribute.value === null || attribute.value.type === "Literal") return false;
  if (attribute.value.type !== "JSXExpressionContainer") return false;
  return isDefinitelyUndefinedValue(attribute.value.expression, sourceCode);
}

// Both selector forms become one matcher over the import specifier as written.
function compileSource(target, index) {
  if (target.sourcePattern !== undefined) {
    const label = `restricted-jsx targets[${index}].sourcePattern`;
    const [regex] = requirePatterns([target.sourcePattern], label);
    return { ...target, matchesSource: (source) => regex.test(source) };
  }
  if (target.source === undefined) return target;
  return { ...target, matchesSource: (source) => source === target.source };
}

module.exports = {
  meta: {
    type: "problem",
    docs: {
      description: "restrict configured JSX elements and require props on imported components",
      recommended: false,
    },
    schema,
    messages: {
      restricted: "{{message}}",
      spreadProp: "Write the required '{{prop}}' prop explicitly after any spread: {{message}}",
    },
  },
  create(context) {
    const targets = validateOptions(context.options).map(compileSource);
    if (targets.length === 0) return {};
    const suppressed = ruleSuppression(context, "restricted-jsx");
    const reported = new WeakMap();
    const elementTargets = targets.filter((target) => target.element !== undefined);
    const importTargets = targets.filter((target) => target.matchesSource !== undefined);

    function emit(node, messageId, data) {
      if (suppressed(node)) return;
      const key = `${messageId}:${data.prop ?? ""}:${data.message}`;
      if (!rememberFinding(reported, node, key)) return;
      context.report({ node, messageId, data });
    }

    function checkTarget(node, target) {
      if (target.requiredProp !== undefined) {
        if (target.requiredProp === "children" && hasJsxChildren(node)) return;
        const { state, last } = effectiveAttribute(node.attributes, target.requiredProp);
        if (
          state === "absent" ||
          (state === "explicit" && isUndefinedAttribute(last, context.sourceCode))
        ) {
          emit(node, "restricted", { message: target.message });
          return;
        }
        if (state === "spread" && target.reportSpread === true) {
          emit(node, "spreadProp", { prop: target.requiredProp, message: target.message });
        }
        return;
      }
      if (target.attribute !== undefined) {
        const { state, last } = effectiveAttribute(node.attributes, target.attribute);
        if (state === "explicit" && attributeLiteralValue(last) === target.value) {
          emit(node, "restricted", { message: target.message });
        }
        return;
      }
      emit(node, "restricted", { message: target.message });
    }

    return {
      JSXOpeningElement(node) {
        const tag = intrinsicName(node.name);
        if (tag !== null) {
          for (const target of elementTargets) {
            if (target.element === tag) checkTarget(node, target);
          }
          return;
        }
        if (importTargets.length === 0) return;
        const resolved = resolveJsxImport(node.name, context);
        if (!resolved) return;
        for (const target of importTargets) {
          if (target.matchesSource(resolved.source) && target.imported === resolved.imported) {
            checkTarget(node, target);
          }
        }
      },
    };
  },
};

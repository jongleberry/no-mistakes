"use strict";

const { parse: parseShell } = require("shell-quote");
const { isFunction, unwrapExpression } = require("./async-ast");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { literalString, propertyName } = require("./logical-call");

const EXEC_ARGV_METHODS = new Set([
  "child_process.spawn",
  "child_process.spawnSync",
  "child_process.execFile",
  "child_process.execFileSync",
  "child_process.fork",
]);
const EXEC_SHELL_METHODS = new Set(["child_process.exec", "child_process.execSync"]);

function staticShellArguments(command) {
  if (/[\\$`\r\n]/.test(command)) return [];
  const words = parseShell(command);
  if (!words.every((word) => typeof word === "string")) return [];
  const [executable, script] = words;
  if (!executable || executable.startsWith("~")) return [];
  if (/^(?:node|bash|sh)$/.test(executable) && script && !/^[-~]/.test(script)) return [script];
  return executable.includes("/") ? [executable] : [];
}

function executionCwd(input, context) {
  const argument = unwrapExpression(input);
  if (argument?.type === "Identifier") {
    const binding = resolveVariable(argument, context);
    if (binding?.references.some((ref) => !ref.init && ref.identifier !== argument)) return null;
  }
  const node = unwrapContainer(argument, context);
  if (!node || isFunction(node)) return undefined;
  if (node.type !== "ObjectExpression") return null;
  if (node.properties.some((property) => property.type !== "Property" || property.computed))
    return null;
  const cwd = node.properties.findLast((property) => propertyName(property.key) === "cwd");
  if (cwd?.kind === "get") return null;
  const value = unwrapExpression(cwd?.value);
  return value?.type === "Literal" && value.value === null ? undefined : value;
}

function collectExecutedArguments(node, binding, context, visit) {
  if (EXEC_ARGV_METHODS.has(binding)) {
    const [cmd, argv, options] = node.arguments;
    const argsNode = unwrapContainer(argv, context);
    const cwd = executionCwd(argsNode?.type === "ArrayExpression" ? options : argv, context);
    if (cmd?.type !== "SpreadElement") visit(cmd, cwd);
    if (argsNode?.type === "ArrayExpression") {
      for (const el of argsNode.elements) {
        if (el?.type !== "SpreadElement") visit(el, cwd);
      }
    }
  } else if (EXEC_SHELL_METHODS.has(binding)) {
    const cwd = executionCwd(node.arguments[1], context);
    if (cwd === null) return;
    const cmd = unwrapContainer(node.arguments[0], context);
    const command = literalString(cmd);
    if (command !== null) {
      for (const arg of staticShellArguments(command)) visit(arg, cwd);
    } else if (cmd?.type === "TemplateLiteral") {
      for (const expr of cmd.expressions) visit(expr, cwd);
    } else {
      visit(cmd, cwd);
    }
  }
}

function unwrapContainer(input, context) {
  const node = unwrapExpression(input);
  if (node?.type !== "Identifier") return node;
  const init = stableConstInitializer(node, context, new Set());
  return init ? unwrapExpression(init) : node;
}

module.exports = { collectExecutedArguments };

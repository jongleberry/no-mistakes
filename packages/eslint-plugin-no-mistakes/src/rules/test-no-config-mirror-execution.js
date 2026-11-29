"use strict";

const { parse: parseShell } = require("shell-quote");
const { isFunction, unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { propertyName } = require("./logical-call");
const { isUnshadowedGlobal } = require("./test-no-fixed-temp-paths-bindings");

const EXEC_ARGV_METHODS = new Set([
  "child_process.spawn",
  "child_process.spawnSync",
  "child_process.execFile",
  "child_process.execFileSync",
  "child_process.fork",
]);
const EXEC_SHELL_METHODS = new Set(["child_process.exec", "child_process.execSync"]);

const SCRIPT_INTERPRETERS = new Set(["node", "bash", "sh"]);

function scriptArgument(interpreter, args, textOf) {
  const first = textOf(args[0]);
  const skipFlag = first === "--" || (interpreter !== "node" && first === "-n");
  const argument = skipFlag ? args[1] : args[0];
  const path = textOf(argument);
  return path && !/^[-~]/.test(path) ? argument : null;
}

function staticShellScript(command) {
  if (/[\\$`\r\n]/.test(command)) return null;
  const words = parseShell(command);
  if (!words.every((word) => typeof word === "string")) return null;
  const [executable, ...args] = words;
  if (SCRIPT_INTERPRETERS.has(executable)) {
    return scriptArgument(executable, args, (value) => value);
  }
  return executable?.includes("/") && !executable.startsWith("~") ? executable : null;
}

function hasOtherContainerUses(input, context, array = false) {
  const node = unwrapExpression(input);
  if (node?.type !== "Identifier") return false;
  const binding = resolveVariable(node, context);
  return binding?.references.some(
    ({ init, identifier }) =>
      !init &&
      identifier !== node &&
      !(
        array &&
        identifier.parent?.type === "SpreadElement" &&
        identifier.parent.parent?.type === "ArrayExpression"
      ),
  );
}

function executionCwd(input, context) {
  if (hasOtherContainerUses(input, context)) return null;
  const node = unwrapContainer(input, context);
  if (!node || isFunction(node)) return undefined;
  if (node.type !== "ObjectExpression") return null;
  if (node.properties.some((property) => property.type !== "Property" || property.computed))
    return null;
  const cwd = node.properties.findLast((property) => propertyName(property.key) === "cwd");
  if (cwd?.kind === "get") return null;
  const value = unwrapExpression(cwd?.value);
  if (value?.type === "Literal" && value.value === null) return undefined;
  return isUnshadowedGlobal(value, "undefined", context) ? undefined : value;
}

function templateScriptArgument(template, executionText) {
  if (template.expressions.length !== 1) return null;
  const [expression] = template.expressions;
  const value = executionText(expression);
  const parts = template.quasis.map(({ value }) => value.cooked);
  if (value === null || parts.some((part) => part === null)) return null;
  return staticShellScript(parts.join(value)) === value ? expression : null;
}

function argvInterpreter(executable, executionText, context) {
  if (
    executable?.type === "MemberExpression" &&
    memberPropertyName(executable) === "execPath" &&
    isUnshadowedGlobal(unwrapExpression(executable.object), "process", context)
  ) {
    return "node";
  }
  const name = executionText(executable);
  return SCRIPT_INTERPRETERS.has(name) ? name : null;
}

function collectExecutedArguments(node, binding, context, executionText, visit) {
  if (EXEC_ARGV_METHODS.has(binding)) {
    const [cmd, argv, options] = node.arguments;
    const argsNode = unwrapContainer(argv, context);
    const cwd = executionCwd(argsNode?.type === "ArrayExpression" ? options : argv, context);
    if (binding === "child_process.fork" || /[/\\]/.test(executionText(cmd) ?? "")) visit(cmd, cwd);
    const interpreter = argvInterpreter(unwrapContainer(cmd, context), executionText, context);
    if (
      interpreter &&
      argsNode?.type === "ArrayExpression" &&
      !hasOtherContainerUses(argv, context, true)
    ) {
      const script = scriptArgument(interpreter, argsNode.elements, executionText);
      if (script) visit(script, cwd);
    }
  } else if (EXEC_SHELL_METHODS.has(binding)) {
    const cwd = executionCwd(node.arguments[1], context);
    if (cwd === null) return;
    const cmd = unwrapContainer(node.arguments[0], context);
    if (cmd?.type === "TemplateLiteral" && cmd.expressions.length) {
      const script = templateScriptArgument(cmd, executionText);
      if (script) visit(script, cwd);
    } else {
      const command = executionText(cmd);
      const script = command === null ? null : staticShellScript(command);
      if (script) visit(script === command ? cmd : script, cwd);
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

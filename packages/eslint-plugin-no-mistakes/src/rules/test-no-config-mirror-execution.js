"use strict";

const { parse: parseShell } = require("shell-quote");
const { isFunction, unwrapExpression } = require("./async-ast");
const {
  memberPropertyName,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const { propertyName } = require("./logical-call");
const { hasDirectorySeparator } = require("./test-no-config-mirror-path-identity");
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
  if (interpreter === "node" && path === "inspect") return null;
  if (!path || path === "-" || path.startsWith("~")) return null;
  return first === "--" || !path.startsWith("-") ? argument : null;
}

function staticShellScript(command) {
  if (/[\\$`%!^'\r\n]/.test(command)) return null;
  if (!/^[^"[\]{}]*(?:"[^"]*"[^"[\]{}]*)*$/.test(command)) return null;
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

function isOmitted(node, context) {
  return (
    !node ||
    (node.type === "Literal" && node.value === null) ||
    isUnshadowedGlobal(node, "undefined", context)
  );
}

function isExecutionCallback(node, context) {
  if (isFunction(node)) return true;
  if (node?.type !== "Identifier") return false;
  const variable = resolveVariable(node, context);
  return (
    variable?.defs.length === 1 &&
    variable.defs[0].node.type === "FunctionDeclaration" &&
    !variable.references.some((reference) => reference.isWrite() && !reference.init)
  );
}

function executionOptions(input, context, allowCallback) {
  const node = unwrapContainer(input, context);
  if (isOmitted(node, context) || (allowCallback && isExecutionCallback(node, context))) return [];
  if (hasOtherContainerUses(input, context)) return null;
  if (node.type !== "ObjectExpression") return null;
  return node.properties.every(
    (property) => property.type === "Property" && property.kind === "init" && !property.computed,
  )
    ? node.properties
    : null;
}

function optionValue(options, name) {
  const property = options.findLast((entry) => propertyName(entry.key) === name);
  return unwrapExpression(property?.value);
}

function sharedUrlArgument(node, context) {
  let current = node;
  let shared = false;
  const seen = new Set();
  while (current?.type === "Identifier") {
    const initializer = stableConstInitializer(current, context, seen);
    if (!initializer) return false;
    shared ||= hasOtherContainerUses(current, context);
    current = unwrapExpression(initializer);
  }
  return shared && current?.type === "NewExpression";
}

function executionCwd(options, context) {
  if (options === null) return null;
  const value = optionValue(options, "cwd");
  if (sharedUrlArgument(value, context)) return null;
  return isOmitted(value, context) ? undefined : value;
}

function exactArgumentVector(options, context) {
  if (options === null) return false;
  return ["shell", "windowsVerbatimArguments"].every((name) => {
    const option = optionValue(options, name);
    return isOmitted(option, context) || (option.type === "Literal" && option.value === false);
  });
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

function runsForkModule(options, executionText, context) {
  const executable = unwrapContainer(optionValue(options, "execPath"), context);
  const args = optionValue(options, "execArgv");
  const argv = unwrapContainer(args, context);
  return (
    (isOmitted(executable, context) ||
      argvInterpreter(executable, executionText, context) === "node") &&
    (isOmitted(argv, context) ||
      (argv.type === "ArrayExpression" &&
        !argv.elements.length &&
        !hasOtherContainerUses(args, context, true)))
  );
}

function collectExecutedArguments(node, binding, context, executionText, visit) {
  if (EXEC_ARGV_METHODS.has(binding)) {
    const [cmd, argv, optionsArgument] = node.arguments;
    const argsNode = unwrapContainer(argv, context);
    const options = executionOptions(
      argsNode?.type === "ArrayExpression" || isOmitted(argsNode, context) ? optionsArgument : argv,
      context,
      binding === "child_process.execFile" || binding === "child_process.execFileSync",
    );
    const cwd = executionCwd(options, context);
    if (!exactArgumentVector(options, context)) return;
    if (binding === "child_process.fork") {
      const script = scriptArgument("node", [cmd], executionText);
      if (
        script &&
        !sharedUrlArgument(script, context) &&
        runsForkModule(options, executionText, context)
      ) {
        visit(script, cwd);
      }
      return;
    }
    if (hasDirectorySeparator(executionText(cmd) ?? "", context.cwd)) visit(cmd, cwd);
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
    const cwd = executionCwd(executionOptions(node.arguments[1], context, true), context);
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

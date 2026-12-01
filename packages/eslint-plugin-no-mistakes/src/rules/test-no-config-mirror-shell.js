"use strict";

const { parse: parseShell } = require("shell-quote");

const SCRIPT_INTERPRETERS = new Set(["node", "bash", "sh"]);

function scriptInterpreter(executable) {
  const name = /\.exe$/i.test(executable ?? "")
    ? executable.slice(0, -4).toLowerCase()
    : executable;
  return SCRIPT_INTERPRETERS.has(name) ? name : null;
}

function scriptArgument(interpreter, args, textOf) {
  const first = textOf(args[0]);
  const skipFlag = first === "--" || (interpreter !== "node" && first === "-n");
  const argument = skipFlag ? args[1] : args[0];
  const path = textOf(argument);
  if (interpreter === "node" && path === "inspect") return null;
  if (!path || path === "-" || path.startsWith("~")) return null;
  if (first === "--") return argument;
  if (path.startsWith("-") || (interpreter !== "node" && path.startsWith("+"))) return null;
  return argument;
}

function staticShellScript(command) {
  if (/[\\$`%!^\r\n]/.test(command)) return null;
  if (!/^(?:[ \t]|[^\s"'[\]{}]|"[^"]*")*$/.test(command)) return null;
  const words = parseShell(command);
  if (!words.every((word) => typeof word === "string")) return null;
  const [executable, ...args] = words;
  const interpreter = scriptInterpreter(executable);
  if (interpreter) {
    return scriptArgument(interpreter, args, (value) => value);
  }
  if (!executable?.includes("/") || executable.startsWith("~")) return null;
  return /^[A-Za-z_][A-Za-z0-9_]*\+?=/.test(executable) ? null : executable;
}

module.exports = { scriptArgument, scriptInterpreter, staticShellScript };

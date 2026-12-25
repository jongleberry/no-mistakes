import type { SQLStatement } from "sql-template-strings";
import { log } from "@example/log";
import { DEFAULT_LABEL } from "./given-logger.mts";

const DEFAULTS = { label: "none" };

function format(value: unknown) {
  return String(value);
}

export function importedDefault(statement: SQLStatement) {
  statement.values.forEach((v = DEFAULT_LABEL) => format(v));
}

export function spreadDefaults(statement: SQLStatement) {
  statement.values.forEach((v) => format({ ...DEFAULTS, v }));
}

export function importedProperty(statement: SQLStatement) {
  statement.values.forEach((v) => format({ label: DEFAULT_LABEL, v }));
}

export function mappedDefaults(statement: SQLStatement) {
  log(statement.values.map((v) => ({ ...DEFAULTS, v })));
}

export function outsideCallback(statement: SQLStatement) {
  log(statement.text, DEFAULT_LABEL, { ...DEFAULTS });
}

export function statementDefault(statement: SQLStatement) {
  statement.values.forEach((v = statement) => format(v));
}

export function statementProperty(statement: SQLStatement) {
  statement.values.forEach((v) => format({ ...DEFAULTS, statement, v }));
}

export function statementSpread(statement: SQLStatement) {
  statement.values.forEach((v) => format({ ...statement, v }));
}

export function givenArguments(_statement: SQLStatement) {
  log(arguments);
}

export function outerName(statement: SQLStatement) {
  const DEFAULTS = statement;
  log({ ...DEFAULTS });
}

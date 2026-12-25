import { query } from "@example/db";
import { log } from "@example/log";
import {
  givenArguments,
  importedDefault,
  importedProperty,
  mappedDefaults,
  outerName,
  outsideCallback,
  spreadDefaults,
  statementDefault,
  statementProperty,
  statementSpread,
} from "./given-constant-helpers.mts";
import { lockedById, orderById } from "./given-helpers.mts";

export async function importedDefaultBeside(id: string) {
  const s = orderById(id);
  importedDefault(s);
  await query(s); // CLEAN
}

export async function spreadDefaultsBeside(id: string) {
  const s = orderById(id);
  spreadDefaults(s);
  await query(s); // CLEAN
}

export async function importedPropertyBeside(id: string) {
  const s = orderById(id);
  importedProperty(s);
  await query(s); // CLEAN
}

export async function mappedDefaultsBeside(id: string) {
  const s = orderById(id);
  mappedDefaults(s);
  await query(s); // CLEAN
}

export async function outsideCallbackBeside(id: string) {
  const s = orderById(id);
  outsideCallback(s);
  await query(s); // CLEAN
}

export async function statementDefaultBeside(id: string) {
  const s = orderById(id);
  statementDefault(s);
  await query(s); // GAP
}

export async function statementPropertyBeside(id: string) {
  const s = orderById(id);
  statementProperty(s);
  await query(s); // GAP
}

export async function statementSpreadBeside(id: string) {
  const s = orderById(id);
  statementSpread(s);
  await query(s); // GAP
}

export async function givenArgumentsBeside(id: string) {
  const s = orderById(id);
  givenArguments(s);
  await query(s); // GAP
}

export async function outerNameBeside(id: string) {
  const s = orderById(id);
  outerName(s);
  await query(s); // GAP
}

export async function lockedStatement(id: string) {
  const s = lockedById(id);
  spreadDefaults(s);
  await query(s); // LOCK
}

export async function secondName(id: string) {
  const s = orderById(id);
  const other = s;
  log(s.text, { other });
  await query(s); // GAP
}

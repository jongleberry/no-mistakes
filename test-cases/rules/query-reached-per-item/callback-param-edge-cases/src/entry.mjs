import { api, mutableApi, safeNoop, writeAudit, writeRow } from "./sink.mjs";
import {
  batchViaLocalHelper,
  batchViaNamedIteratorStep,
  forEachWithDefault,
  forwardToExempted,
  getBatch,
  makeUncalledClosure,
  makeUncalledGenerator,
} from "./helpers.mjs";

mutableApi.write = safeNoop;

export function runDefaultOmitted(rows) {
  return forEachWithDefault(rows);
}

export function runDefaultUndefined(rows) {
  return forEachWithDefault(rows, undefined);
}

export function runDefaultOverridden(rows) {
  return forEachWithDefault(rows, safeNoop);
}

export function runNestedMember(rows) {
  return forEachWithDefault(rows, api.v1.write);
}

export function runMutatedMember(rows) {
  return forEachWithDefault(rows, mutableApi.write);
}

export function runExemptedPostgres(rows) {
  return forwardToExempted(rows, writeRow);
}

export function runNonExemptedAudit(rows) {
  return forwardToExempted(rows, writeAudit);
}

export function runFactoryClean(rows) {
  return getBatch()(rows, safeNoop);
}

export function runFactoryDirty(rows) {
  return getBatch()(rows, writeRow);
}

export function runLocalHelperClean(rows) {
  return batchViaLocalHelper(rows, safeNoop);
}

export function runLocalHelperDirty(rows) {
  return batchViaLocalHelper(rows, writeRow);
}

export function runUncalledClosure(rows) {
  return makeUncalledClosure(rows, writeRow);
}

export function runUncalledClosureClean(rows) {
  return makeUncalledClosure(rows, safeNoop);
}

export function runNamedIteratorClean(rows) {
  return batchViaNamedIteratorStep(rows, safeNoop);
}

export function runNamedIteratorDirty(rows) {
  return batchViaNamedIteratorStep(rows, writeRow);
}

export function runUncalledGenerator(rows) {
  return makeUncalledGenerator(rows, writeRow);
}

export function runUncalledGeneratorClean(rows) {
  return makeUncalledGenerator(rows, safeNoop);
}

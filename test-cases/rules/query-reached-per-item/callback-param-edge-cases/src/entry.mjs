import "./patch.mjs";
import { api, mutableApi, patchedRepo, repo, safeNoop, writeAudit, writeRow } from "./sink.mjs";
import {
  batchReassignedLetStep,
  batchReassignedStep,
  batchShadowed,
  batchUncalledIterPlusDirect,
  batchViaLocalHelper,
  batchViaNamedIteratorStep,
  callWithShadow,
  forEachWithDefault,
  forwardToExempted,
  getBatch,
  invokeAll,
  invokeOne,
  makeUncalledClosure,
  makeUncalledGenerator,
  outerViaExemptedLocal,
  outerWithClean,
  prepareBound,
  saveCustomMapHandler,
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

export function runStandaloneInvoke(fns) {
  invokeAll(fns);
  return invokeOne(writeRow);
}

export function runPrepareBound(rows) {
  return prepareBound(rows, writeRow);
}

export function runShadowedStep(rows) {
  return batchShadowed(rows, writeRow);
}

export function runOuterWithClean(groups) {
  return outerWithClean(groups, safeNoop);
}

export function runShadowingWrite(rows) {
  return callWithShadow(rows, safeNoop);
}

export function runCustomMapStore() {
  return saveCustomMapHandler(writeRow);
}

export function runViaExemptedLocalPostgres(rows) {
  return outerViaExemptedLocal(rows, writeRow);
}

export function runViaExemptedLocalAudit(rows) {
  return outerViaExemptedLocal(rows, writeAudit);
}

export function runImportedObjectMethod(rows) {
  return forEachWithDefault(rows, repo.save);
}

export function runReassignedStep(rows) {
  return batchReassignedStep(rows, writeRow);
}

export function runReassignedLetStep(rows) {
  return batchReassignedLetStep(rows, writeRow);
}

export function runUncalledIterPlusDirect(rows) {
  return batchUncalledIterPlusDirect(rows, writeRow);
}

export function runCrossFilePatchedRepo(rows) {
  return forEachWithDefault(rows, patchedRepo.save);
}

export function runConditionalCallback(rows, flag) {
  return forEachWithDefault(rows, flag ? () => writeRow(0) : () => {});
}

export function runReassignedLocalClosure(rows) {
  let cb = () => writeRow(0);
  cb = () => {};
  return forEachWithDefault(rows, cb);
}

export function runStaticAliasImport(rows) {
  const aliasWrite = writeRow;
  return forEachWithDefault(rows, aliasWrite);
}

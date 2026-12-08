import { api, writeRow } from "./sink.mjs";
import defaultApi from "./default_api.mjs";
import defaultWrite from "./default_fn.mjs";
import * as barrel from "./barrel.mjs";
import {
  ambiguousApi,
  importedRepo,
  nsStar,
  reexportedDefault,
  renamedApi,
  starApi,
} from "./barrel.mjs";
import { deepApi } from "./deep1.mjs";
import { forEachWithDefault } from "./helpers.mjs";

export function runRenamedReexport(rows) {
  return forEachWithDefault(rows, renamedApi.write);
}

export function runStarReexport(rows) {
  return forEachWithDefault(rows, starApi.write);
}

export function runAmbiguousStarReexport(rows) {
  return forEachWithDefault(rows, ambiguousApi.write);
}

export function runNamespaceStarReexport(rows) {
  return forEachWithDefault(rows, nsStar.write);
}

export function runReexportedDefault(rows) {
  return forEachWithDefault(rows, reexportedDefault.write);
}

export function runImportedThenExported(rows) {
  return forEachWithDefault(rows, importedRepo.save);
}

export function runTooDeepChain(rows) {
  return forEachWithDefault(rows, deepApi.write);
}

export function runNamespaceMember(rows) {
  return forEachWithDefault(rows, barrel.renamedApi.write);
}

export function runNamespaceBare(rows) {
  return forEachWithDefault(rows, barrel.renamedApi);
}

export function runMissingMember(rows) {
  return forEachWithDefault(rows, api.v1.missing);
}

export function runPastLeafMember(rows) {
  return forEachWithDefault(rows, api.v1.write.deeper);
}

const localApi = { write: () => {} };

export function runNullishDefault(rows, cb) {
  return forEachWithDefault(rows, cb ?? writeRow);
}

export function runUnknownGlobal(rows) {
  return forEachWithDefault(rows, someGlobalCallback);
}

export function runLocalObjectMember(rows) {
  return forEachWithDefault(rows, localApi.write);
}

export function runDefaultImportMember(rows) {
  return forEachWithDefault(rows, defaultApi.write);
}

export function runDefaultImportCallback(rows) {
  return forEachWithDefault(rows, defaultWrite);
}

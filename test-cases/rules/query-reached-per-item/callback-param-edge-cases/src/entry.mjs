import { api, mutableApi, safeNoop, writeAudit, writeRow } from './sink.mjs';
import { forEachWithDefault, forwardToExempted } from './helpers.mjs';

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

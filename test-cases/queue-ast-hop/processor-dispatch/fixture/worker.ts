import { Worker } from 'bullmq';
import * as unrelated from './unrelated';
import literal from './literal';
import * as dispatchers from './literal';
import ambiguousDefault from './ambiguous-default';
import callback from './callback';
import imported from './imported';
import importedUnresolvedProcessor from './imported-unresolved-processor';
import { IMPORTED_GUARD_JOB, IMPORTED_INLINE, IMPORTED_MUTABLE_LET, IMPORTED_MUTABLE_VAR, IMPORTED_SKIP, MISSING_JOB } from './job-names.js';
import importedInequalityLiteralProcessor from './inequality-imported';
import importedInequalityLocalProcessor from './inequality-imported-local';
import importedInequalityImportedProcessor from './inequality-imported-constant';
import importedInequalityLiteralGuard from './inequality-imported-literal-guard';
import importedInequalityLocalGuard from './inequality-imported-local-guard';
import importedInequalityImportedGuard from './inequality-imported-constant-guard';
const LOCAL_CONSTANT_JOB = 'local-constant-job';
import * as computedDynamic from './computed-dynamic';
import { makeWorker } from './factory';
import * as mixed from './mixed';
import * as computed from './computed';
import * as comparison from './comparison';
import * as cases from './cases';
import * as ambiguous from './ambiguous';
new Worker('unrelated', unrelated);
new Worker('literal', literal);
new Worker('mixed', mixed);
new Worker('computed', computed);
new Worker('comparison', comparison);
new Worker('cases', cases);
new Worker('inline', (job) => ({ name: 'result', data: job.data }), { name: 'options' });
new Worker('inline-literal', (task) => {
  // The processor parameter can use another name.
  if (task.name === 'alpha') return;
});
new Worker('inline-mixed', ({ name: jobName }) => {
  if (jobName === 'known') return;
  return handlers[jobName]();
});
declare const handlers: Record<string, Function>;
declare function handle(job: { name: string }): unknown;
const INLINE_LOCAL_SKIP = 'inline-local-skip';
new Worker('ambiguous', ambiguous);
// An inline namespace dispatcher must not adopt the module's static processor names.
new Worker('inline-namespace', (job) => dispatchers[job.name](job));
new Worker('ambiguous-default', ambiguousDefault);
new Worker('computed-dynamic', computedDynamic);
new Worker('namespace-member', dispatchers.default);
makeWorker('factory-dynamic', (job) => dispatchers[job.name](job));
makeWorker('factory-literal', dispatchers.default);
makeWorker('factory-default', literal);
new Worker('callback', callback);
new Worker('imported', imported);
new Worker('imported-inline', (job) => {
  if (job.name === IMPORTED_INLINE) return;
});
new Worker('imported-unresolved', (job) => {
  if (job.name === MISSING_JOB) return;
});
new Worker('imported-mixed', (job) => {
  if (job.name === IMPORTED_INLINE) return;
  if (job.name === MISSING_JOB) return;
});
new Worker('local-constant', (job) => {
  if (job.name !== LOCAL_CONSTANT_JOB) return;
});
new Worker('imported-file-unresolved', importedUnresolvedProcessor);
import { run as alias } from './literal';
import forward from './forward';
new Worker('alias', alias);
new Worker('forwarded', forward);
import arrow from './arrow';
import indirect from './indirect';
new Worker('arrow', arrow);
new Worker('indirect', indirect);
new Worker('inline-inequality-literal', (job) => {
  if (job.name != 'inline-literal-skip') return handle(job);
});
new Worker('inline-inequality-local', (job) => {
  if (job.name !== INLINE_LOCAL_SKIP) return handle(job);
});
new Worker('inline-inequality-imported', (job) => {
  if (job.name !== IMPORTED_SKIP) return handle(job);
});
new Worker('imported-inequality-literal', importedInequalityLiteralProcessor);
new Worker('imported-inequality-local', importedInequalityLocalProcessor);
new Worker('imported-inequality-imported', importedInequalityImportedProcessor);
new Worker('inequality-imported', (job) => {
  if (job.name !== IMPORTED_GUARD_JOB) return;
});
new Worker('imported-inequality-literal-guard', importedInequalityLiteralGuard);
new Worker('imported-inequality-local-guard', importedInequalityLocalGuard);
new Worker('imported-inequality-imported-guard', importedInequalityImportedGuard);
new Worker('inequality-literal', (job) => {
  if (job.name != 'inequality-literal-job') return;
});
new Worker('inequality-throw', (job) => {
  if (job.name !== 'inequality-throw-job') { throw new Error('skip'); }
});
new Worker('imported-mutable-let', (job) => {
  if (job.name === IMPORTED_MUTABLE_LET) return;
});
new Worker('imported-mutable-var', (job) => {
  if (job.name === IMPORTED_MUTABLE_VAR) return;
});

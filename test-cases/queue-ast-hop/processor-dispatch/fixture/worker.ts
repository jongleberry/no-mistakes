import { Worker } from 'bullmq';
import * as unrelated from './unrelated';
import literal from './literal';
import * as dispatchers from './literal';
import ambiguousDefault from './ambiguous-default';
import callback from './callback';
import imported from './imported';
import importedUnresolvedProcessor from './imported-unresolved-processor';
import { IMPORTED_INLINE, MISSING_JOB } from './job-names.js';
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

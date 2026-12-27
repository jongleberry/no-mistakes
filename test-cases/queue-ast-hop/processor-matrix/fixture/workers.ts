import { Worker } from 'bullmq';
import externalEqual from './external-equal';
import externalGuard from './external-guard';
import externalSwitch from './external-switch';
import { SEND as RENAMED, SEND } from './names';
import { FORWARDED } from './barrel';
const LOCAL = 'send';
const JOB = LOCAL;
new Worker('literal-equal', (job) => {
  if (job.name === 'send') handle(job.data);
});
new Worker('literal-after', (job) => {
  if (job.name === 'send') return;
  handle(job);
});
new Worker('literal-else', (job) => {
  if (job.name === 'send') handle(job.data);
  else other(job);
});
new Worker('literal-guard', (job) => {
  if (job.name !== 'send') return;
  handle(job.data);
});
new Worker('literal-mismatch', (job) => {
  if (job.name !== 'send') return other(job);
  handle(job.data);
});
new Worker('literal-switch', (job) => {
  switch (job.name) { case 'send': handle(job.data); }
});
new Worker('literal-default', (job) => {
  switch (job.name) { case 'send': return handle(job.data); default: other(job); }
});
new Worker('local-equal', (job) => {
  if (job.name === LOCAL) handle(job.data);
});
new Worker('local-after', (job) => {
  if (job.name === LOCAL) return;
  handle(job);
});
new Worker('local-else', (job) => {
  if (job.name === LOCAL) handle(job.data);
  else other(job);
});
new Worker('local-guard', (job) => {
  if (job.name !== LOCAL) return;
  handle(job.data);
});
new Worker('local-mismatch', (job) => {
  if (job.name !== LOCAL) return other(job);
  handle(job.data);
});
new Worker('local-switch', (job) => {
  switch (job.name) { case LOCAL: handle(job.data); }
});
new Worker('local-default', (job) => {
  switch (job.name) { case LOCAL: return handle(job.data); default: other(job); }
});
new Worker('alias-equal', (job) => {
  if (job.name === JOB) handle(job.data);
});
new Worker('alias-after', (job) => {
  if (job.name === JOB) return;
  handle(job);
});
new Worker('alias-else', (job) => {
  if (job.name === JOB) handle(job.data);
  else other(job);
});
new Worker('alias-guard', (job) => {
  if (job.name !== JOB) return;
  handle(job.data);
});
new Worker('alias-mismatch', (job) => {
  if (job.name !== JOB) return other(job);
  handle(job.data);
});
new Worker('alias-switch', (job) => {
  switch (job.name) { case JOB: handle(job.data); }
});
new Worker('alias-default', (job) => {
  switch (job.name) { case JOB: return handle(job.data); default: other(job); }
});
new Worker('import-equal', (job) => {
  if (job.name === SEND) handle(job.data);
});
new Worker('import-after', (job) => {
  if (job.name === SEND) return;
  handle(job);
});
new Worker('import-else', (job) => {
  if (job.name === SEND) handle(job.data);
  else other(job);
});
new Worker('import-guard', (job) => {
  if (job.name !== SEND) return;
  handle(job.data);
});
new Worker('import-mismatch', (job) => {
  if (job.name !== SEND) return other(job);
  handle(job.data);
});
new Worker('import-switch', (job) => {
  switch (job.name) { case SEND: handle(job.data); }
});
new Worker('import-default', (job) => {
  switch (job.name) { case SEND: return handle(job.data); default: other(job); }
});
new Worker('renamed-equal', (job) => {
  if (job.name === RENAMED) handle(job.data);
});
new Worker('renamed-after', (job) => {
  if (job.name === RENAMED) return;
  handle(job);
});
new Worker('renamed-else', (job) => {
  if (job.name === RENAMED) handle(job.data);
  else other(job);
});
new Worker('renamed-guard', (job) => {
  if (job.name !== RENAMED) return;
  handle(job.data);
});
new Worker('renamed-mismatch', (job) => {
  if (job.name !== RENAMED) return other(job);
  handle(job.data);
});
new Worker('renamed-switch', (job) => {
  switch (job.name) { case RENAMED: handle(job.data); }
});
new Worker('renamed-default', (job) => {
  switch (job.name) { case RENAMED: return handle(job.data); default: other(job); }
});
new Worker('barrel-equal', (job) => {
  if (job.name === FORWARDED) handle(job.data);
});
new Worker('barrel-after', (job) => {
  if (job.name === FORWARDED) return;
  handle(job);
});
new Worker('barrel-else', (job) => {
  if (job.name === FORWARDED) handle(job.data);
  else other(job);
});
new Worker('barrel-guard', (job) => {
  if (job.name !== FORWARDED) return;
  handle(job.data);
});
new Worker('barrel-mismatch', (job) => {
  if (job.name !== FORWARDED) return other(job);
  handle(job.data);
});
new Worker('barrel-switch', (job) => {
  switch (job.name) { case FORWARDED: handle(job.data); }
});
new Worker('barrel-default', (job) => {
  switch (job.name) { case FORWARDED: return handle(job.data); default: other(job); }
});
new Worker('external-equal', externalEqual);
new Worker('external-guard', externalGuard);
new Worker('external-switch', externalSwitch);

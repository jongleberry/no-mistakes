import changedThrows from './changed-throws-external';
import changedHandles from './changed-handles-external';
import changedCases from './changed-cases-external';
import changedFallback from './changed-fallback-external';
import changedEqual from './changed-equal-external';
import { Worker } from 'bullmq';
let SEND = 'send-email';
SEND = 'send-invoice';
new Worker('changed-equal', (job) => {
  if (job.name === SEND) return send(job.data);
});
new Worker('changed-fallback', (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
});
new Worker('changed-guard', (job) => {
  if (job.name !== SEND) return; return send(job.data);
});
new Worker('changed-cases', (job) => {
  switch (job.name) { case SEND: return send(job.data); }
});
new Worker('changed-handles', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
});
new Worker('changed-throws', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
});
new Worker('changed-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
});
new Worker('changed-fallback-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); return wrap(job.data); });
  return send(job.data);
});
new Worker('changed-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); } });
  return send(job.data);
});
new Worker('changed-handles-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } });
  return send(job.data);
});
new Worker('changed-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('changed-equal-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('changed-fallback-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); return wrap(job.data); }
  inner();
  return send(job.data);
});
new Worker('changed-cases-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('changed-handles-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } }
  inner();
  return send(job.data);
});
new Worker('changed-throws-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});
new Worker('changed-equal-external', changedEqual);
new Worker('changed-fallback-external', changedFallback);
new Worker('changed-cases-external', changedCases);
new Worker('changed-handles-external', changedHandles);
new Worker('changed-throws-external', changedThrows);

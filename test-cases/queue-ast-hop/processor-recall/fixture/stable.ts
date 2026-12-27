import stableThrows from './stable-throws-external';
import stableHandles from './stable-handles-external';
import stableCases from './stable-cases-external';
import stableFallback from './stable-fallback-external';
import stableEqual from './stable-equal-external';
import { Worker } from 'bullmq';
let SEND = 'send-email';
new Worker('stable-equal', (job) => {
  if (job.name === SEND) return send(job.data);
});
new Worker('stable-fallback', (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
});
new Worker('stable-guard', (job) => {
  if (job.name !== SEND) return; return send(job.data);
});
new Worker('stable-cases', (job) => {
  switch (job.name) { case SEND: return send(job.data); }
});
new Worker('stable-handles', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
});
new Worker('stable-throws', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
});
new Worker('stable-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
});
new Worker('stable-fallback-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); return wrap(job.data); });
  return send(job.data);
});
new Worker('stable-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); } });
  return send(job.data);
});
new Worker('stable-handles-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } });
  return send(job.data);
});
new Worker('stable-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('stable-equal-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('stable-fallback-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); return wrap(job.data); }
  inner();
  return send(job.data);
});
new Worker('stable-cases-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('stable-handles-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } }
  inner();
  return send(job.data);
});
new Worker('stable-throws-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});
new Worker('stable-equal-external', stableEqual);
new Worker('stable-fallback-external', stableFallback);
new Worker('stable-cases-external', stableCases);
new Worker('stable-handles-external', stableHandles);
new Worker('stable-throws-external', stableThrows);

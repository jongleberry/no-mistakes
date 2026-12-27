import variableThrows from './variable-throws-external';
import variableHandles from './variable-handles-external';
import variableCases from './variable-cases-external';
import variableFallback from './variable-fallback-external';
import variableEqual from './variable-equal-external';
import { Worker } from 'bullmq';
var SEND = 'send-email';
new Worker('variable-equal', (job) => {
  if (job.name === SEND) return send(job.data);
});
new Worker('variable-fallback', (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
});
new Worker('variable-guard', (job) => {
  if (job.name !== SEND) return; return send(job.data);
});
new Worker('variable-cases', (job) => {
  switch (job.name) { case SEND: return send(job.data); }
});
new Worker('variable-handles', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
});
new Worker('variable-throws', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
});
new Worker('variable-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
});
new Worker('variable-fallback-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); return wrap(job.data); });
  return send(job.data);
});
new Worker('variable-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); } });
  return send(job.data);
});
new Worker('variable-handles-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } });
  return send(job.data);
});
new Worker('variable-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('variable-equal-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('variable-fallback-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); return wrap(job.data); }
  inner();
  return send(job.data);
});
new Worker('variable-cases-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('variable-handles-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } }
  inner();
  return send(job.data);
});
new Worker('variable-throws-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});
new Worker('variable-equal-external', variableEqual);
new Worker('variable-fallback-external', variableFallback);
new Worker('variable-cases-external', variableCases);
new Worker('variable-handles-external', variableHandles);
new Worker('variable-throws-external', variableThrows);

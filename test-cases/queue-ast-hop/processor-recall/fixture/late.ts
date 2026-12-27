import lateHandles from './late-handles-external';
import lateFallback from './late-fallback-external';
import { Worker } from 'bullmq';
new Worker('late-equal', (job) => {
  if (job.name === SEND) return send(job.data);
});
new Worker('late-fallback', (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
});
new Worker('late-guard', (job) => {
  if (job.name !== SEND) return; return send(job.data);
});
new Worker('late-cases', (job) => {
  switch (job.name) { case SEND: return send(job.data); }
});
new Worker('late-handles', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
});
new Worker('late-throws', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
});
new Worker('late-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
});
new Worker('late-fallback-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); return wrap(job.data); });
  return send(job.data);
});
new Worker('late-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); } });
  return send(job.data);
});
new Worker('late-handles-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } });
  return send(job.data);
});
new Worker('late-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('late-equal-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('late-fallback-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); return wrap(job.data); }
  inner();
  return send(job.data);
});
new Worker('late-cases-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('late-handles-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } }
  inner();
  return send(job.data);
});
new Worker('late-throws-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});
new Worker('late-fallback-external', lateFallback);
new Worker('late-handles-external', lateHandles);
const SEND = 'send-email';

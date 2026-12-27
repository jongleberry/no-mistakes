import satisfiesHandles from './satisfies-handles-external';
import satisfiesFallback from './satisfies-fallback-external';
import { Worker } from 'bullmq';
const SEND = 'send-email' satisfies string;
new Worker('satisfies-equal', (job) => {
  if (job.name === SEND) return send(job.data);
});
new Worker('satisfies-fallback', (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
});
new Worker('satisfies-guard', (job) => {
  if (job.name !== SEND) return; return send(job.data);
});
new Worker('satisfies-cases', (job) => {
  switch (job.name) { case SEND: return send(job.data); }
});
new Worker('satisfies-handles', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
});
new Worker('satisfies-throws', (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
});
new Worker('satisfies-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
});
new Worker('satisfies-fallback-callback', (job) => {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); return wrap(job.data); });
  return send(job.data);
});
new Worker('satisfies-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); } });
  return send(job.data);
});
new Worker('satisfies-handles-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } });
  return send(job.data);
});
new Worker('satisfies-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('satisfies-equal-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('satisfies-fallback-named', (job) => {
  function inner() { if (job.name === SEND) return send(job.data); return wrap(job.data); }
  inner();
  return send(job.data);
});
new Worker('satisfies-cases-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('satisfies-handles-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); } }
  inner();
  return send(job.data);
});
new Worker('satisfies-throws-named', (job) => {
  function inner() { switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});
new Worker('satisfies-fallback-external', satisfiesFallback);
new Worker('satisfies-handles-external', satisfiesHandles);

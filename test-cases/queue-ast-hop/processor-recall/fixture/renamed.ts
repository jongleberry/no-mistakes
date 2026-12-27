import { Worker } from 'bullmq';
import { SEND as NAME } from './names';
new Worker('renamed-equal-callback', (job) => {
  [1].forEach(() => { if (job.name === NAME) return send(job.data); });
  return send(job.data);
});
new Worker('renamed-cases-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case NAME: return send(job.data); } });
  return send(job.data);
});
new Worker('renamed-throws-callback', (job) => {
  [1].forEach(() => { switch (job.name) { case NAME: return send(job.data); default: throw new Error('unknown'); } });
  return send(job.data);
});
new Worker('renamed-equal-named', (job) => {
  function inner() { if (job.name === NAME) return send(job.data); }
  inner();
  return send(job.data);
});
new Worker('renamed-cases-named', (job) => {
  function inner() { switch (job.name) { case NAME: return send(job.data); } }
  inner();
  return send(job.data);
});
new Worker('renamed-throws-named', (job) => {
  function inner() { switch (job.name) { case NAME: return send(job.data); default: throw new Error('unknown'); } }
  inner();
  return send(job.data);
});

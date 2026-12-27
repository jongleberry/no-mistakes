import { Worker } from 'bullmq';
import { BASE, SEND, RENAMED } from './names';
import { JOB } from './mutable';
import nested from './nested';
const LOCAL = 'a';

new Worker('conditional', async (job) => {
  if (strict) {
    if (job.name !== 'a') return;
  }
  await handle(job);
});
new Worker('loop', (job) => {
  while (strict) {
    if (job.name !== LOCAL) return;
    break;
  }
  handle(job);
});
new Worker('caught', (job) => {
  try {
    if (job.name !== BASE) throw new Error('skip');
  } catch {
    handle(job);
  }
});
new Worker('callback', (job) => {
  items.forEach(() => {
    if (job.name !== BASE) return;
  });
  handle(job);
});
new Worker('earlier', (job) => {
  handle(job);
  if (job.name !== BASE) return;
});
new Worker('successive', (job) => {
  if (job.name !== 'a') return;
  if (job.name !== 'b') return;
  handle(job);
});
new Worker('throwing', async (job) => {
  if (job.name !== BASE) throw await handle(job);
});
new Worker('nested', nested);
new Worker('equal', (job) => {
  const BASE = getName();
  if (job.name === BASE) handle(job);
});
new Worker('label', (job, BASE) => {
  switch (job.name) {
    case BASE: handle(job);
  }
});
new Worker('guard', (job, BASE) => {
  if (job.name !== BASE) return;
  handle(job);
});
new Worker('mutable', (job) => {
  if (job.name === JOB) handle(job);
});
new Worker('named', (job) => {
  if (job.name === SEND) handle(job);
});
new Worker('renamed', (job) => {
  if (job.name !== RENAMED) return;
  handle(job);
});
new Worker('alias-shadow', (job) => {
  const SEND = BASE;
  if (job.name === SEND) handle(job);
});
new Worker('nested-filters', (job) => {
  if (job.name !== 'a') {
    if (job.name !== 'b') return;
    handleB(job);
    return;
  }
  handleA(job);
});
new Worker('error-argument', (job) => {
  if (job.name !== BASE) throw new Error(handle(job));
});

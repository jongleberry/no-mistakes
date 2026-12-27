import { SEND as NAME } from './names';
export default function process(job) {
  [1].forEach(() => { switch (job.name) { case NAME: return send(job.data); } });
  return send(job.data);
}

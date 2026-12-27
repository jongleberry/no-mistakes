import { SEND } from './names';
export default function process(job) {
  [1].forEach(() => { if (job.name === SEND) return send(job.data); });
  return send(job.data);
}

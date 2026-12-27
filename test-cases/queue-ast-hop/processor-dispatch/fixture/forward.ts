import { process as dispatch } from './mixed';
export default function process(job: { name: string }) {
  if (job.name === 'known') return;
  return dispatch(job);
}

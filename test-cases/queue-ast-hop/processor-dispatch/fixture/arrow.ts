import { process as dispatch } from './mixed';
export default (job: { name: string }) => {
  if (job.name === 'known') return;
  return dispatch(job);
};

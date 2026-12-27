import { process as dispatch } from './mixed';
const processor = (job: { name: string }) => {
  if (job.name === 'known') return;
  return dispatch(job);
};
export default processor;

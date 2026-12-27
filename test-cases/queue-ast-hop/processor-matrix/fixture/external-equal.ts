const LOCAL = 'send';
const JOB = LOCAL;
export default (job) => {
  if (job.name === JOB) handle(job.data);
};

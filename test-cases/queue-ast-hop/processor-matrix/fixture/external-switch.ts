const LOCAL = 'send';
const JOB = LOCAL;
export default (job) => {
  switch (job.name) { case JOB: handle(job.data); }
};

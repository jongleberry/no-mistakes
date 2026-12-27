export default (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
};
const SEND = 'send-email';

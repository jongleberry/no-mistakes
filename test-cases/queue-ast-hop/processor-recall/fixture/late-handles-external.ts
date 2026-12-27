export default (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
};
const SEND = 'send-email';

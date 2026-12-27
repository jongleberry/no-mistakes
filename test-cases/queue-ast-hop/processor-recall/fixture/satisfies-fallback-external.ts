const SEND = 'send-email' satisfies string;
export default (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
};

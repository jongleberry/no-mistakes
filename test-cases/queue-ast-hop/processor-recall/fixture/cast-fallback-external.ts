const SEND = 'send-email' as const;
export default (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
};

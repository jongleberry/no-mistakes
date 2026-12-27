const SEND = 'send-email' as const;
export default (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
};

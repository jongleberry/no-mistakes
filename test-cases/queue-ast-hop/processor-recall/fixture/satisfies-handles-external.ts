const SEND = 'send-email' satisfies string;
export default (job) => {
  switch (job.name) { case SEND: return send(job.data); default: return wrap(job.data); }
};

let SEND = 'send-email'; SEND = 'send-invoice';
export default (job) => {
  if (job.name === SEND) return send(job.data); return wrap(job.data);
};

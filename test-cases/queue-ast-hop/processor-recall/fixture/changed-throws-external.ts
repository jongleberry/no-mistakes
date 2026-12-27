let SEND = 'send-email'; SEND = 'send-invoice';
export default (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
};

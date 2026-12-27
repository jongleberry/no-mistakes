var SEND = 'send-email';
export default (job) => {
  switch (job.name) { case SEND: return send(job.data); default: throw new Error('unknown'); }
};

import { SEND } from "./names";

export default function process(job) {
  switch (job.name) {
    case SEND:
      return send(job.data);
    default:
      break;
  }
  return save(job.data);
}

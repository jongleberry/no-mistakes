import { SEND } from "./names";

export default async function process(job) {
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(job.data);
  }
}

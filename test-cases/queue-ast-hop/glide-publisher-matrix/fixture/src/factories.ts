import { BroadcastWorker } from "glide-mq";
export default function createWorker(name, processor) {
  return new BroadcastWorker(name, processor, { subjects: ["orders.*"] });
}
function listed(name, processor) {
  return new BroadcastWorker(name, processor, { subjects: ["orders.*"] });
}
export { listed };
export function filtered(name, processor, opts = { subjects: ["orders.*"] }) {
  return new BroadcastWorker(name, processor, opts);
}

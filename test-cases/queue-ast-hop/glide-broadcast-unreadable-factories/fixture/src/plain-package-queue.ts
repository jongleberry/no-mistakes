import { Queue } from "glide-mq";

const queue = new Queue("plainPkg");
export const enqueuePlainPackage = () => queue.add("j", {});

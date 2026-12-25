import { Queue } from "bullmq";

export { listed };

const listed = new Queue("listed");

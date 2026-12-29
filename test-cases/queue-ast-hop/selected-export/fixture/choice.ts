import { Queue } from "bullmq";
const q12 = new Queue("choice");
q12.add("a", {});
q12.add("b", {});

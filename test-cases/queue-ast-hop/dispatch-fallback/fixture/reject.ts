import { Queue } from "bullmq";
const q2 = new Queue("reject");
q2.add("a", {});
q2.add("b", {});

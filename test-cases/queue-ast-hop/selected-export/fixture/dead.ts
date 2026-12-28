import { Queue } from "bullmq";
const q13 = new Queue("dead");
q13.add("a", {});
q13.add("b", {});

import { Queue } from "bullmq";
const q1 = new Queue("common");
q1.add("a", {});
q1.add("b", {});

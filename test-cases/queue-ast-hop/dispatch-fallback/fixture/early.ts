import { Queue } from "bullmq";
const q6 = new Queue("early");
q6.add("a", {});
q6.add("b", {});

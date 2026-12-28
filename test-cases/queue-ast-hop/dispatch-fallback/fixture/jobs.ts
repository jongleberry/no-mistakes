import { Queue } from "bullmq";
const q0 = new Queue("fallback");
q0.add("a", {});
q0.add("b", {});

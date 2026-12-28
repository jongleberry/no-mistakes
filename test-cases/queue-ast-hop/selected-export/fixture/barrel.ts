import { Queue } from "bullmq";
const q11 = new Queue("barrel");
q11.add("a", {});
q11.add("b", {});

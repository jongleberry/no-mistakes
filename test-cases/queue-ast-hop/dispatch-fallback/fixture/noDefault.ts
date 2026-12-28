import { Queue } from "bullmq";
const q15 = new Queue("noDefault");
q15.add("a", {});
q15.add("b", {});

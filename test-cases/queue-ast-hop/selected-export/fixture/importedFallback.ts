import { Queue } from "bullmq";
const q18 = new Queue("importedFallback");
q18.add("a", {});
q18.add("b", {});

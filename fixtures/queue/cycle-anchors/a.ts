import { Worker } from "bullmq";
import { beta, sink } from "./queues";

new Worker("alpha", async () => sink.add("archive", {}));
new Worker("alpha", async () => beta.add("send", {}));
new Worker("alpha", async () => beta.add("retry", {}));

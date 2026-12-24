import { Worker } from "bullmq";

new Worker("mail", async () => {});
new Worker("digest", async () => {});
new Worker("shared", async () => {});

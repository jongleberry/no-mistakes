import { Worker } from "bullmq";

new Worker("mail", async () => {});
new Worker("digest", async () => {});
new Worker("shared", async () => {});
new Worker("tuned", async () => {});
new Worker("mixed", async () => {});

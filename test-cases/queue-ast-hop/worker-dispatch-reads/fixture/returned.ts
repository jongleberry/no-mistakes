import { Worker } from "bullmq";

new Worker("q", ({ name }) => name);

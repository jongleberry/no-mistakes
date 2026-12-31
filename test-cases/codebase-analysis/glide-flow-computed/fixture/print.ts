import { Worker } from "glide-mq";
new Worker("print", async job => job.data, { connection: { addresses: [{ host: "127.0.0.1", port: 6379 }] } });

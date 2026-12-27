import { createWorker, enqueueMail } from "./local";
createWorker(name, handler);
enqueueMail(queue, job, {});

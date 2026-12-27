import { makeWorker, send } from "./barrel";
import * as factories from "./namespace";
makeWorker(name, handler);
send(queue, job, {});
factories.enqueueMail(queue, job, {});

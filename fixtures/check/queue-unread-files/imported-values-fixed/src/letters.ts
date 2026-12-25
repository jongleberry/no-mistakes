import { Queue } from "bullmq";
import { makeEnqueue } from "@shop/jobs";
import { SEND } from "./legacy/wrapper-jobs";

const letterQueue = new Queue("letters");
const send = makeEnqueue(letterQueue, SEND);

export const sendLetter = (id: string) => send({ id }, {});

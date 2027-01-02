import { FlowProducer } from "glide-mq";
import { extra as undefined } from "./extra";
const flow = new FlowProducer();
flow.add({ queueName: "mail", name: "imported", ...(delay ? { opts } : undefined) });

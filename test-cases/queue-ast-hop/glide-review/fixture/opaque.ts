import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
const changed = { queueName: "press", name: "obsolete" };
changed.name = "other";
flow.add({ queueName: "press", name: "one", children: [changed] });
flow.add({ queueName: "press", name: "two", children: [makeChild()] });
flow.add({ queueName: "press", name: "three", children: getChildren() });
flow.add({ queueName: "press", name: "four", children: [unknownChild] });

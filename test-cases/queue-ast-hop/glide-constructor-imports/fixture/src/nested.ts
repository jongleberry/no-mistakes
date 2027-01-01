import { Queue, Worker } from "glide-mq";
import { Client } from "./helpers";
import { sweep } from "@fixture/maintenance";
const queue = new Queue("outer");
new Worker("outer", async job => {
  new Client("client", async event => {
    switch (event.name) {
      case "repeat":
        await sweep();
        await queue.add("repeat", {});
    }
  });
});

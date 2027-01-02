import { Broadcast as Stream } from "glide-mq";
import * as mq from "glide-mq";
import Redis from "ioredis";

new Stream("orders").publish("created", {});
new mq.Broadcast("orders").publish("paid", {});
new Redis().publish(channel, {});

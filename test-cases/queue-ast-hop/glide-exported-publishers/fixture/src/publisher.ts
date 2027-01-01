import { events } from "./streams";
import stream, { orders as renamed, cache, pending } from "./index";
import * as streams from "./index";

events.publish("created", {});
renamed.publish("created", {});
stream.publish("created", {});
streams.orders.publish("created", {});
pending.publish("created", {});
require("./streams").events.publish("created", {});
cache.publish("created", {});
import { local } from "./streams";
local.publish("created", {});
require("./common.cjs").events.publish("created", {});

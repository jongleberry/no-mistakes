import { make } from "./missing";
import { fromBarrel } from "./barrel";
import { client } from "some-package";

make().publish("created", {});
const stream = make();
stream.publish("updated", {});
fromBarrel().publish("deleted", {});
client().publish("created", {});
const external = client();
external.publish("updated", {});

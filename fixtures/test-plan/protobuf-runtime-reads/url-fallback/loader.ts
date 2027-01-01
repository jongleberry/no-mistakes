import { loadSync } from "@grpc/proto-loader";
import * as protobuf from "protobufjs";

loadSync(new URL("./hero.proto", import.meta.url).pathname);
protobuf.load([
  new URL("./first.proto", import.meta.url),
  new URL("./second.proto", import.meta.url).pathname,
  new URL("./third.proto", import.meta.url),
  new URL("./fourth.proto", import.meta.url).pathname,
]);

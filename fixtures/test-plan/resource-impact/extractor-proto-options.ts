import { load as grpcLoad } from "@grpc/proto-loader";
import * as grpc from "@grpc/proto-loader";
import { loadSync as pbLoad } from "protobufjs";
import * as pb from "protobufjs";
import { join } from "node:path";

export function readContracts(options: any, dirs: string[]) {
  grpcLoad(["a.proto", "b.proto"], { includeDirs: ["first", "second"] });
  grpc.loadSync("c.proto", { includeDirs: [join(__dirname, "schemas")] });
  require("@grpc/proto-loader").load("d.proto", { includeDirs: ["schemas"] });
  grpc.load("unknown.proto", { includeDirs: dirs });
  grpcLoad("variable.proto", options);
  require("@grpc/proto-loader").loadSync("spread.proto", { ...options });
  grpcLoad(["dynamic.proto", join(__dirname, "absolute.proto")], { includeDirs: ["known", options.dir] });
  grpcLoad("computed.proto", { [options.key]: dirs });
  grpcLoad("empty.proto", { includeDirs: [] });
  grpcLoad("ordinary.proto", { keepCase: true });
  pbLoad("pb.proto", options);
  pb.load("namespace.proto", { includeDirs: dirs });
  require("protobufjs").loadSync("inline.proto", options);
  new pb.Root().load("root.proto", options);
  grpcLoad("local.proto", { includeDirs: [__dirname, import.meta.dirname, ""] });
}

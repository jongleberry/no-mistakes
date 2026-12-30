import * as path from "node:path";
import * as protoLoader from "@grpc/proto-loader";
import { loadSync as esmLoadSync } from "@grpc/proto-loader";
import * as protobuf from "protobufjs";
import { Root } from "protobufjs";

const { load, loadSync } = require("@grpc/proto-loader");

export function loadProtoLoaderVariants(dynamicName: string) {
  load(path.join(__dirname, "cjs-async.proto"));
  loadSync(path.resolve(__dirname, "cjs-sync.proto"));
  protoLoader.loadSync(path.join(__dirname, "ns-sync.proto"));
  require("@grpc/proto-loader").loadSync(path.join(__dirname, "inline-loader.proto"));
  esmLoadSync(path.join(__dirname, "esm-sync.proto"));
  loadSync([path.join(__dirname, "a.proto"), path.resolve(__dirname, "b.proto")]);
  const savedPath = path.join(__dirname, "saved.proto");
  loadSync(savedPath);

  loadSync(dynamicName);
  loadSync([path.join(__dirname, "static-in-mixed.proto"), dynamicName]);
}

export function loadProtobufJsVariants() {
  new Root().loadSync(path.join(__dirname, "root-sync.proto"));
  new protobuf.Root().load(path.resolve(__dirname, "root-async.proto"));
  const root = new Root();
  root.loadSync(path.join(__dirname, "bound-root.proto"));
  protobuf.loadSync("top-level.proto");
  require("protobufjs").loadSync(path.join(__dirname, "inline-pb.proto"));
}

class LocalRoot {
  loadSync(_p: string) {}
}

export function negativeControls(other: any) {
  new LocalRoot().loadSync(path.join(__dirname, "ignored-local.proto"));

  {
    const loadSync = (_p: string) => {};
    loadSync(path.join(__dirname, "ignored-shadowed-loader.proto"));
  }

  {
    const __dirname = "/other";
    loadSync(path.join(__dirname, "ignored-shadowed-dirname.proto"));
  }

  let reassignedRoot = new Root();
  reassignedRoot = other;
  reassignedRoot.loadSync(path.join(__dirname, "ignored-reassigned.proto"));
}

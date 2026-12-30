import { loadSync } from "@grpc/proto-loader";
import { join } from "node:path";

const parent = join(__dirname, "..");
loadSync("hero.proto", { includeDirs: [parent] });

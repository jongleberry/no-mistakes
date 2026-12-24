import { readFileSync } from "node:fs";

const data = readFileSync("swift-packages/isolated/Sources/IsoLib/ModelS.swift", "utf8");

export async function GET() {
  return Response.json({ data });
}

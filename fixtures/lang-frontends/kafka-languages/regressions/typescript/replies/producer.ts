import type { FastifyReply as Reply } from "fastify";
import type { Response } from "express";
import type { FastifyReply } from "broker-sdk";

export function handler(rep: Reply, out: Response, broker: FastifyReply) {
  rep.code(201).header("x", "y").send("orders");
  out.status(200).send("orders");
  broker.code(201).send("broker");
}
export class Handler {
  constructor(private readonly res: Response) {}
  run() {
    this.res.status(200).send("orders");
  }
}
export function shadow<Response>(out: Response) {
  out.status(200).send("shadow");
}

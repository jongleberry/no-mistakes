import * as delivery from "@example/delivery";
import * as local from "@example/local";

export const courier = delivery.client;
export const preview = local.client;

export function makeCache() {
  return Bun.redis;
}

export function makePreview() {
  return Bun.sql;
}

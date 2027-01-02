import express from "express";
import { http } from "msw";
export function register() {
  {
    var http = express.Router();
  }
  http.get("/nested", (_, res) => res.end());
  return http;
}

export function direct() {
  var http = express.Router();
  http.get("/direct", (_, res) => res.end());
  return http;
}

export const mock = http.get("/outside", () => new Response());

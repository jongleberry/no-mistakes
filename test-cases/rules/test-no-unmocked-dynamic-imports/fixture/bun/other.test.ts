import { mock } from "another";
mock.module("other", () => ({}));
await import("other");

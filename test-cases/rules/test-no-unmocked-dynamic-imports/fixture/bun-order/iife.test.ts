import { mock } from "bun:test";
import "./iife-lazy";
mock.module("./iife-dep", () => ({ a: 2 }));

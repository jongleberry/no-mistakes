import { mock } from "bun:test";
mock.module("eager", () => ({}));
import "./eager";

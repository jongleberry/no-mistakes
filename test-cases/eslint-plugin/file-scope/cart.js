import { vi } from "vitest";
import { request } from "node:http";

vi.mock("./prices");
fetch("/cart");
request("/cart");

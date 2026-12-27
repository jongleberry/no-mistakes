import { app } from "./index";
import { web } from "../../web/src";
import { api } from "../../api/src";

test("shared", () => expect([app, web, api]).toHaveLength(3));

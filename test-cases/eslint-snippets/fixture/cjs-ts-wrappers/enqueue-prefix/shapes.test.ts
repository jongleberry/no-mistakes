import { vi } from "vitest";
import vt from "vitest";
import { enqueueJob as job } from "@example/jobs";

const { "enqueueJob": quoted, enqueueOther, ...rest } = require("@example/jobs");
vi.mocked(quoted).mockResolvedValue(undefined);
vi.mocked(enqueueOther).mockResolvedValue(undefined);
void rest;

const { ["enqueueTask"]: computed } = require("@example/jobs");
vi.mocked(computed).mockResolvedValue(undefined);

const { enqueueJob: nested } = require("@example/jobs");
void nested;
const { enqueueJob: { run } } = require("@example/jobs");
void run;

const ns = require("@example/jobs");
const { enqueueJob: fromNs } = ns;
vi.mocked(fromNs).mockResolvedValue(undefined);

(0, ns).vi.mocked(quoted).mockResolvedValue(undefined);

vt.vi.mocked(job).mockResolvedValue(undefined);

const { ...onlyRest } = require("vitest");
onlyRest.mocked(quoted).mockResolvedValue(undefined);

var api;
var api = require("vitest");
api.vi.mocked(job).mockResolvedValue(undefined);

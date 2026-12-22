import { vi } from "vitest";
import { jest } from "@jest/globals";
import type { Mock } from "vitest";
import * as queue from "./queue";
import { enqueueEmail } from "./queue";
import { enqueueAudit } from "./audit";
import type { ExternalDeps, QueueHandler } from "./external-types";
import type { QueueWorker } from "./queue";

type BaseDeps = {
  enqueueInherited: typeof queue.enqueueEmail;
};

type QueueDeps = {
  enqueueContinuation?: typeof queue.enqueueEmail;
  enqueueNow: typeof queue.enqueueEmail;
  enqueueOptional: typeof queue.enqueueEmail | undefined;
  enqueueFromImport: typeof import("./queue").enqueueEmail;
  enqueueViaAlias: QueueAlias;
  enqueueViaWorker: QueueWorker;
  enqueueViaNested: BaseDeps["enqueueInherited"];
  enqueueOtherModule: typeof import("./audit").enqueueAudit;
  formatEmail: typeof queue.formatEmail;
  enqueueUnresolved: () => Promise<void>;
  enqueueUnion: typeof queue.enqueueEmail | typeof import("./audit").enqueueAudit;
  "enqueueQuoted": typeof queue.enqueueEmail;
};

type QueueAlias = typeof queue.enqueueEmail;
type AuditDeps = { enqueueAudit: typeof import("./audit").enqueueAudit };
type IntersectedDeps = { tag: string } & { enqueueIntersect: typeof queue.enqueueEmail };
type CombinedDeps = QueueDeps & { enqueueDigest: typeof queue.enqueueEmail };

interface BaseQueueDeps {
  enqueueFromBase: typeof queue.enqueueEmail;
}

interface QueueInterface extends BaseQueueDeps {
  enqueueLater?: typeof queue.enqueueEmail;
  enqueueSync: typeof queue.enqueueEmail;
  enqueueAuditOnly: typeof import("./audit").enqueueAudit;
  formatSummary: typeof queue.formatEmail;
}

// Indexed access: type alias (optional, required, NonNullable, Parameters, Mock)
const a = vi.fn<NonNullable<QueueDeps["enqueueContinuation"]>>();
const b = vi.fn<QueueDeps["enqueueContinuation"]>(async () => undefined);
const c = vi.fn<QueueDeps["enqueueNow"]>();
const d = vi.fn<NonNullable<QueueDeps["enqueueOptional"]>>();
const e = vi.fn<QueueDeps["enqueueFromImport"]>();
const f = vi.fn<QueueDeps["enqueueViaAlias"]>();
const g = vi.fn<QueueDeps["enqueueViaWorker"]>();
const h = vi.fn<QueueDeps["enqueueViaNested"]>();
const i = vi.fn<QueueDeps["enqueueQuoted"]>();
const j = vi.fn<IntersectedDeps["enqueueIntersect"]>();
const k = vi.fn<CombinedDeps["enqueueDigest"]>();
const l = vi.fn<Parameters<QueueDeps["enqueueNow"]>>();
const m = vi.fn<(...args: Parameters<NonNullable<QueueDeps["enqueueContinuation"]>>) => Promise<void>>();
declare let n: Mock<NonNullable<QueueDeps["enqueueContinuation"]>>;

// Indexed access: interface (optional, required, extends, NonNullable)
const p = vi.fn<QueueInterface["enqueueLater"]>();
const q = vi.fn<NonNullable<QueueInterface["enqueueLater"]>>();
const r = vi.fn<QueueInterface["enqueueSync"]>();
const s = vi.fn<QueueInterface["enqueueFromBase"]>();

// Indexed access: unfollowable external type or unresolvable module (key fallback when singleExportPattern matches)
const t = vi.fn<ExternalDeps["enqueueExternal"]>();
const u = vi.fn<NonNullable<ExternalDeps["enqueueExternal"]>>();
const u1 = vi.fn<QueueDeps["enqueueUnresolved"]>();
const u2 = vi.fn<QueueDeps["enqueueUnion"]>();

// Indexed access: namespace / import type object
const v = vi.fn<(typeof queue)["enqueueEmail"]>();
const w = vi.fn<(typeof import("./queue"))["enqueueEmail"]>();
const x = vi.fn<import("./queue")["enqueueEmail"]>();

// Inline import types
const ia = vi.fn<typeof import("./queue").enqueueEmail>();
const ib = vi.fn<import("./queue").enqueueEmail>();
const ic = vi.fn<Parameters<typeof import("./queue").enqueueEmail>>();
const id = vi.fn<NonNullable<typeof import("./queue").enqueueEmail>>();
declare let ie: Mock<typeof import("./queue").enqueueEmail>;

// Clean twins for indexed access and inline import types
vi.fn<QueueDeps["formatEmail"]>();
vi.fn<QueueDeps["enqueueOtherModule"]>();
vi.fn<AuditDeps["enqueueAudit"]>();
vi.fn<QueueInterface["enqueueAuditOnly"]>();
vi.fn<QueueInterface["formatSummary"]>();
vi.fn<ExternalDeps["formatExternal"]>();
vi.fn<typeof import("./audit").enqueueAudit>();
vi.fn<typeof import("./queue").formatEmail>();
vi.fn<typeof import("./queue")>();
vi.fn<typeof import("./queue").group.enqueueEmail>();
vi.fn<(payload: import("./queue").EmailPayload) => Promise<void>>();
vi.fn<(recipient: string) => ReturnType<typeof import("./queue").enqueueEmail>>();
vi.fn<QueueHandler>();

// Out-of-scope / unrecognized forms (stay quiet)
function outOfScope<K extends keyof QueueDeps>() {
  type NonNullable<T> = T;
  vi.fn<NonNullable<QueueDeps["enqueueContinuation"]>>();
  vi.fn<QueueDeps[K]>();
  vi.fn<QueueDeps["enqueueNow" | "enqueueQuoted"]>();
}

// vi.mocked / jest.mocked installing behavior (reported)
vi.mocked(queue.enqueueEmail).mockResolvedValue(undefined);
vi.mocked(queue.enqueueEmail).mockResolvedValueOnce(undefined);
vi.mocked(enqueueEmail).mockImplementation(async () => undefined);
vi.mocked(enqueueEmail).mockImplementationOnce(async () => undefined);
vi.mocked(enqueueEmail).withImplementation(async () => undefined, () => undefined);
vi.mocked(enqueueEmail).mockReturnValue(Promise.resolve());
vi.mocked(enqueueEmail).mockReturnValueOnce(Promise.resolve());
vi.mocked(enqueueEmail).mockReturnThis();
vi.mocked(enqueueEmail).mockRejectedValue(new Error("boom"));
vi.mocked(enqueueEmail).mockRejectedValueOnce(new Error("boom"));
vi.mocked(enqueueEmail).mockThrow(new Error("boom"));
vi.mocked(enqueueEmail).mockThrowOnce(new Error("boom"));
jest.mocked(enqueueEmail).mockResolvedValue(undefined);

// vi.mocked saved in const and called later (reported)
const mockedEnqueue = vi.mocked(enqueueEmail);
mockedEnqueue.mockResolvedValue(undefined);
const namedEnqueue = mockedEnqueue.mockName("email");
namedEnqueue.mockImplementation(async () => undefined);

// Chained mock calls (one report per chain)
vi.mocked(enqueueEmail).mockClear().mockResolvedValue(undefined);
vi.mocked(enqueueEmail).mockReset().mockResolvedValueOnce(undefined).mockResolvedValueOnce(undefined);
vi.mocked(enqueueEmail).mockResolvedValueOnce(undefined).mockClear();

// Clean twins: non-installing vi.mocked / jest.mocked calls and unrelated modules
vi.mocked(queue.enqueueEmail).mockClear();
vi.mocked(queue.enqueueEmail).mockReset();
vi.mocked(queue.enqueueEmail).mockRestore();
const pending = vi.mocked(queue.enqueueEmail).mock.results.map((result) => result.value);
const calls = vi.mocked(queue.enqueueEmail).mock.calls;
vi.mocked(queue.enqueueEmail);
jest.mocked(enqueueEmail).mockClear();
vi.mocked(enqueueEmail).mockClear().mockReset();
const readOnlyEnqueue = vi.mocked(enqueueEmail);
readOnlyEnqueue.mockClear();
readOnlyEnqueue.mockReset();
readOnlyEnqueue.mockRestore();
void readOnlyEnqueue.mock.results;
vi.mocked(enqueueAudit).mockResolvedValue(undefined);
vi.mocked(queue.formatEmail).mockResolvedValue(undefined);

// Out-of-scope vi.mocked forms (stay quiet)
let mutableMocked = vi.mocked(enqueueEmail);
mutableMocked = vi.mocked(enqueueAudit);
mutableMocked.mockResolvedValue(undefined);
vi.mocked(queue).enqueueEmail.mockResolvedValue(undefined);
void [a, b, c, d, e, f, g, h, i, j, k, l, m, n, p, q, r, s, t, u, u1, u2, v, w, x, ia, ib, ic, id, ie, pending, calls];

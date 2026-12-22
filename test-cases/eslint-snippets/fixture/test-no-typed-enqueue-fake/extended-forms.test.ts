import { vi } from "vitest";
import type { Mock, MockedFunction } from "vitest";
import type { Mock as CustomMock } from "./custom-types";
import * as vitest from "vitest";
import * as queues from "./queue";
import { enqueueEmail } from "./queue";
import { enqueueAudit } from "./audit";

vi.fn<typeof queues.enqueueEmail>();
jest.fn<typeof queues.enqueueEmail>();
vi.fn<Parameters<typeof enqueueEmail>, ReturnType<typeof enqueueEmail>>();
jest.fn<ReturnType<typeof queues.enqueueEmail>, Parameters<typeof queues.enqueueEmail>>();
vi.fn<(...args: Parameters<typeof enqueueEmail>) => Promise<void>>();
let fakeA: Mock<typeof enqueueEmail>;
let fakeB: MockedFunction<typeof queues.enqueueEmail>;
let fakeC: vitest.Mock<Parameters<typeof enqueueEmail>, Promise<void>>;
let fakeD: jest.MockedFunction<typeof enqueueEmail>;
const castA = vi.mocked(enqueueEmail).mockResolvedValue(undefined);
const castB = jest.mocked(enqueueEmail).mockImplementation(async () => undefined);
const castC = vi.mocked(queues.enqueueEmail).mockReturnValue(Promise.resolve());

type Deps = { enqueueContinuation?: typeof queues.enqueueEmail; enqueueNow: typeof queues.enqueueEmail; formatEmail: typeof queues.formatEmail };
interface IDeps { enqueueLater?: typeof queues.enqueueEmail; enqueueSync: typeof queues.enqueueEmail; formatEmail: typeof queues.formatEmail; }
type AuditDeps = { enqueueAudit: typeof import("./audit").enqueueAudit };
vi.fn<NonNullable<Deps["enqueueContinuation"]>>();
vi.fn<Deps["enqueueContinuation"]>(async () => undefined);
vi.fn<Deps["enqueueNow"]>();
vi.fn<NonNullable<IDeps["enqueueLater"]>>();
vi.fn<IDeps["enqueueSync"]>();
vi.fn<typeof import("./queue").enqueueEmail>();
const savedMocked = vi.mocked(enqueueEmail);
savedMocked.mockResolvedValue(undefined);
vi.mocked(enqueueEmail).mockClear().mockResolvedValue(undefined);

let custom: CustomMock<typeof enqueueEmail>;
let otherQualified: queues.Other<typeof enqueueEmail>;
vi.fn<(recipient: string) => ReturnType<typeof enqueueEmail>>();
vi.fn<typeof queues>();
vi.mocked(queues);
vi.mocked(() => {});
vi.mocked(enqueueAudit).mockResolvedValue(undefined);
vi.mocked(queues.enqueueEmail).mockClear();
vi.mocked(queues.enqueueEmail).mockReset();
vi.mocked(queues.enqueueEmail).mockRestore();
const pending = vi.mocked(queues.enqueueEmail).mock.results.map((result) => result.value);
vi.fn<AuditDeps["enqueueAudit"]>();
interface IAuditDeps { enqueueAudit: typeof import("./audit").enqueueAudit; }
vi.fn<IAuditDeps["enqueueAudit"]>();
vi.fn<Deps["formatEmail"]>();
vi.fn<IDeps["formatEmail"]>();
vi.fn<typeof import("./audit").enqueueAudit>();
vi.fn<typeof import("./queue").formatEmail>();
const readOnlyMocked = vi.mocked(enqueueEmail);
readOnlyMocked.mockClear();
vi.mocked(enqueueEmail).mockClear().mockReset();
function shadowed(queues: { enqueueEmail: () => void }) {
  type Mock<T> = T;
  type Parameters<T> = T;
  let local: Mock<typeof enqueueEmail>;
  vi.fn<typeof queues.enqueueEmail>();
  vi.fn<Parameters<typeof enqueueEmail>, void>();
  vi.mocked(queues.enqueueEmail).mockResolvedValue(undefined);
}

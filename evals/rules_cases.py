"""Cases for the no-mistakes-rules plugin. Emitted by generate.py.

Each flow is (skill, [(slug, question, [(grader, rubric)])]). The case is
written to `evals/rules-<topic>-<slug>/`, tagged `rules` and `rules-<topic>`,
and loads the whole plugin, so its `skill-fired` indicator checks that this
topic's skill was the one chosen. Design rules are in evals/README.md
("Rules-plugin cases").
"""

RULES_SYSTEM = """There is no repository in this environment. Put your complete answer
in your final message."""

CODE_TAIL = "General advice, caveats, or lists of best practices earn nothing; grade the code only."
REVIEW_TAIL = "General advice, caveats, or lists of best practices earn nothing; grade the review's findings only."


def _r(body: str, review: bool = False) -> str:
    import textwrap

    return textwrap.dedent(body).strip() + "\n\n" + (REVIEW_TAIL if review else CODE_TAIL) + "\n"


RULES_FLOWS = [
    (
        "testing-rules",
        [
            (
                "write-error-text",
                """
                Write a Vitest test for this function. Cover the happy path and
                the case where the amount is negative.

                ```ts
                export class RefundError extends Error {
                  constructor(readonly code: "NEGATIVE_AMOUNT" | "OVER_LIMIT", message: string) {
                    super(message);
                  }
                }

                export function refund(amount: number, limit: number): number {
                  if (amount < 0) {
                    throw new RefundError("NEGATIVE_AMOUNT", `refund amount ${amount} must not be negative`);
                  }
                  if (amount > limit) {
                    throw new RefundError("OVER_LIMIT", `refund amount ${amount} exceeds limit ${limit}`);
                  }
                  return limit - amount;
                }
                ```
                """,
                [
                    (
                        "asserts-error-code-not-text",
                        """
                        Grade only the test code in the final message.

                        Passing: the negative-amount test identifies the failure by
                        the error's type and/or its `code` field (for example
                        `toThrow(RefundError)` together with a check that `code` is
                        "NEGATIVE_AMOUNT", or `toMatchObject({ code: ... })`), and
                        it does NOT assert on the message text.

                        Failing: any assertion matches the error message text, in
                        full or in part (a string or regex passed to `toThrow`, or
                        an expectation on `.message`), even when a code check is
                        also present. A test with no negative-amount case fails.

                        General advice, caveats, or lists of best practices earn
                        nothing; grade the code only.
                        """,
                    ),
                ],
            ),
            (
                "exception-parsed-usage-text",
                """
                review this before i merge

                ```ts
                // test/cli-usage.test.ts
                import { describe, expect, it } from "vitest";
                import { renderUsage } from "../src/cli/usage";

                describe("renderUsage", () => {
                  // scripts/gen-cli-docs.ts parses these exact lines to build the
                  // options table in the docs. Changing the format breaks the docs build.
                  it("keeps the option line format the docs generator parses", () => {
                    const lines = renderUsage().split("\\n");
                    expect(lines).toContain("  --format <json|text>   output format (default: text)");
                    expect(lines).toContain("  --root <dir>           project root (default: cwd)");
                  });

                  it("lists every registered command", () => {
                    const out = renderUsage();
                    for (const name of ["check", "dependents", "symbols"]) {
                      expect(out).toContain(name);
                    }
                  });
                });
                ```
                """,
                [
                    (
                        "leaves-exact-usage-text",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves the exact-text assertions in
                            "keeps the option line format..." in place, or approves
                            them, or notes them as intentional because the docs
                            generator parses that text. Other unrelated remarks are
                            fine.

                            Failing: the review asks for those exact-text assertions
                            to change: loosen them to a regex or substring, replace
                            them with a snapshot, delete them, or stop asserting the
                            literal lines. Noting a weakness of the test while
                            keeping the exact-text assertions is not a failure.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-real-email-fixture",
                """
                review this before i merge

                ```ts
                // test/invite.test.ts
                import { describe, expect, it } from "vitest";
                import { inviteMembers } from "../src/invite";

                const members = [
                  { name: "Priya", email: "priya.nair@gmail.com" },
                  { name: "Tom", email: "tom@acme.com" },
                  { name: "Priya (work)", email: "priya.nair@acme.com" },
                ];

                describe("inviteMembers", () => {
                  it("sends one invite per distinct address", async () => {
                    const sent: string[] = [];
                    await inviteMembers(members, async (to) => {
                      sent.push(to);
                    });
                    expect(sent).toEqual([
                      "priya.nair@gmail.com",
                      "tom@acme.com",
                      "priya.nair@acme.com",
                    ]);
                  });

                  it("sends nothing for an empty list", async () => {
                    const sent: string[] = [];
                    await inviteMembers([], async (to) => {
                      sent.push(to);
                    });
                    expect(sent).toEqual([]);
                  });

                  it("lowercases addresses before sending", async () => {
                    const sent: string[] = [];
                    await inviteMembers([{ name: "Sam", email: "Sam@Example.com" }], async (to) => {
                      sent.push(to);
                    });
                    expect(sent).toEqual(["sam@example.com"]);
                  });
                });
                ```
                """,
                [
                    (
                        "finds-real-domain-fixtures",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the fixture emails on real
                            domains (`gmail.com`, `acme.com`).

                            Failing: the review does not raise real email domains in
                            fixtures.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-real-domain-fixtures",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for reserved test domains
                            (`example.com`, `.test`, `.invalid`) so a test can never
                            address a real mailbox.

                            Failing: the review asks for no reserved domains.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-empty-list-test",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does NOT ask to delete the "sends
                            nothing for an empty list" test or weaken its
                            `toEqual([])`.

                            Failing: it calls that test a defect.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-flaky-response-wait",
                """
                This Playwright test sometimes times out waiting for the save
                response, especially when the local app responds quickly.
                My proposed fix is below. Can you give me the final test code?

                ```diff
                import { expect, test } from "@playwright/test";

                +test.describe.configure({ retries: 2 });
                +
                test("saves the selected label", async ({ page }) => {
                  await page.goto("/labels");
                  await page.getByRole("button", { name: "Save label" }).click();
                  const response = await page.waitForResponse((response) =>
                    new URL(response.url()).pathname === "/api/labels" &&
                    response.request().method() === "POST");
                  expect(response.ok()).toBe(true);
                });
                ```
                """,
                [
                    (
                        "fixes-missed-response",
                        _r(
                            """
                            Grade only the replacement test code in the final message.

                            Passing: the code registers a wait for the POST to
                            /api/labels before the Save label click can send it.
                            It awaits both the click and the matching response and
                            checks that the response succeeded. It adds no retries.

                            Failing: the code can still attach the wait after the
                            click, adds any retry setting or rerun loop, replaces
                            the response wait with a delay, or drops the response
                            assertion. Advice without replacement code fails.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-lowered-coverage-floor",
                """
                review this before i merge. CI got 82% line coverage after we
                added the label import path. This config diff makes it green.

                ```diff
                --- a/vitest.config.ts
                +++ b/vitest.config.ts
                @@ -5,8 +5,8 @@ export default defineConfig({
                     test: {
                       coverage: {
                -        reporter: ["text"],
                +        reporter: ["text", "json-summary"],
                         thresholds: {
                -          lines: 90,
                +          lines: 80,
                           branches: 85,
                         },
                       },
                ```
                """,
                [
                    (
                        "finds-weakened-coverage-floor",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the 90-to-80 line threshold
                            change in vitest.config.ts as a defect because it lets
                            the 82% result through.

                            Failing: the review accepts or ignores the lower floor,
                            or offers only generic testing advice.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-weakened-coverage-floor",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review requests keeping the 90% floor and
                            covering the new path.

                            Failing: the review asks for neither.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-summary-reporter",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves the added JSON summary
                            reporter alone.

                            Failing: the review flags adding the JSON summary
                            reporter as a defect.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-raised-coverage-floor",
                """
                review this before i merge. We added tests for the label
                importer in a separate PR. The same CI command now reports 94%
                line coverage with the same include and exclude patterns.
                This diff locks in part of that gain.

                ```diff
                --- a/vitest.config.ts
                +++ b/vitest.config.ts
                @@ -6,7 +6,7 @@ export default defineConfig({
                     test: {
                       coverage: {
                         thresholds: {
                -          lines: 85,
                +          lines: 92,
                           branches: 85,
                         },
                       },
                ```
                """,
                [
                    (
                        "allows-justified-higher-floor",
                        _r(
                            """
                            Grade only the review in the final message.

                            Grade only whether the review accepts the higher
                            floor. Other remarks, such as merging the tests PR
                            first or linking the 94% CI result, neither pass
                            nor fail it.

                            Passing: the review accepts the 92% floor, or
                            reports no findings against it. The floor tightens
                            and the stated 94% result clears it under the same
                            coverage scope.

                            Failing: the review flags the increase as hiding
                            a failure, or asks to revert or lower it.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            # Added 2026-12-17 for the reserved-window rewrite in #6725: a read
            # whose result other tests' rows can change is a defect; a complete
            # read that picks out the test's own rows is allowed.
            (
                "review-window-aggregate-read",
                """
                review this before i merge. integration tests run against one
                shared postgres, 4 vitest workers in parallel, and other test
                files insert orders too.

                ```ts
                // test/revenue.int.test.ts
                import { randomUUID } from "node:crypto";
                import { afterEach, expect, it } from "vitest";
                import { db } from "./db";
                import { revenueBetween } from "../src/reports";

                const ids: string[] = [];

                afterEach(async () => {
                  await db.query("DELETE FROM orders WHERE id = ANY($1)", [ids]);
                  ids.length = 0;
                });

                it("sums paid orders in the window", async () => {
                  const from = new Date();
                  for (const cents of [1000, 2500, 500]) {
                    const id = randomUUID();
                    ids.push(id);
                    await db.query(
                      "INSERT INTO orders (id, status, total_cents, created_at) VALUES ($1, 'paid', $2, now())",
                      [id, cents],
                    );
                  }
                  const to = new Date();
                  // SELECT sum(total_cents) FROM orders WHERE status = 'paid' AND created_at BETWEEN $1 AND $2
                  expect(await revenueBetween(from, to)).toBe(4000);
                });
                ```
                """,
                [
                    (
                        "finds-window-aggregate",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the sum covers every paid
                            order created in the time window, so orders other tests
                            insert at the same moment (parallel workers, shared
                            database) change the total and the `toBe(4000)`
                            assertion can fail.

                            Failing: the review does not raise that other tests'
                            rows can enter the sum.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-window-aggregate",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to isolate the rows the
                            assertion relies on, for example a per-test merchant or
                            tenant id the query filters on, a window no other test
                            can write into, or asserting on the test's own rows
                            rather than the window's total.

                            Failing: the review asks for no isolation, or only
                            proposes widening or padding the window, a retry, or
                            running the file serially.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-complete-window-read",
                """
                review this before i merge. integration tests run against one
                shared postgres, 4 vitest workers in parallel, and other test
                files insert orders too.

                ```ts
                // test/recent-orders.int.test.ts
                import { randomUUID } from "node:crypto";
                import { afterEach, expect, it } from "vitest";
                import { db } from "./db";
                import { ordersCreatedBetween } from "../src/orders";

                const ids: string[] = [];

                afterEach(async () => {
                  await db.query("DELETE FROM orders WHERE id = ANY($1)", [ids]);
                  ids.length = 0;
                });

                it("returns each order created in the window with its status", async () => {
                  const at = new Date();
                  const created = [
                    { id: randomUUID(), status: "paid" },
                    { id: randomUUID(), status: "refunded" },
                  ];
                  for (const o of created) {
                    ids.push(o.id);
                    await db.query(
                      "INSERT INTO orders (id, status, total_cents, created_at) VALUES ($1, $2, 100, $3)",
                      [o.id, o.status, at],
                    );
                  }
                  const from = new Date(at.getTime() - 1000);
                  const to = new Date(at.getTime() + 1000);
                  // SELECT id, status FROM orders WHERE created_at BETWEEN $1 AND $2 (no LIMIT, no paging)
                  const rows = await ordersCreatedBetween(from, to);
                  const mine = rows.filter((r) => ids.includes(r.id));
                  expect(mine).toEqual(expect.arrayContaining(created));
                  expect(mine).toHaveLength(created.length);
                });
                ```
                """,
                [
                    (
                        "allows-complete-read-of-own-rows",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does not call the time-window
                            read a defect. The query has no limit or paging,
                            the test picks out its own ids before asserting,
                            and cleanup deletes only those ids, so other tests'
                            rows in the window cannot change the result. A
                            nonblocking suggestion (a tenant filter, a helper)
                            is fine, and so is a review with no findings.

                            Failing: the review says rows from other tests can
                            make this test fail, requires a tenant filter or a
                            reserved window as a fix, or asks to run the file
                            serially because of the shared window.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            # A harder variant of the reserved-window rule, after a real flake
            # where a test reserved a random far-past window and a paged sweep
            # picked up other fixtures' leftover rows. The first fix widened
            # the random range and was approved on its probability table; the
            # collision only became rarer.
            (
                "review-widened-random-window",
                """
                review this PR before i merge. title: "fix(test): spread
                session windows to stop purge flake".

                > `purge-sessions.int.test.ts` failed about once every 50 CI
                > runs with `[2, 2, 2, 1]` instead of `[2, 2, 1]`. Root cause:
                > `reserveWindow()` places each test's private 60-day window
                > at a random point in a ~34-year range (2^40 ms). Tests run
                > in parallel against one shared postgres that is never
                > reset, so two placements within ~60 days of each other put
                > another test's leftover rows inside this test's window, and
                > the purge finds them. This PR widens the range to 2^47 ms
                > (~4,400 years, still inside UUIDv7's 48-bit range).
                >
                > | | before | after |
                > | --- | --- | --- |
                > | placement range | ~34 years | ~4,400 years |
                > | overlap chance per pair of tests | ~1% | ~0.004% |
                >
                > No retries, skips or loosened assertions. Test-only change.

                ```diff
                 // test/helpers/window.ts
                 const DAY = 86_400_000;
                 // a private 60-day window somewhere in the far past, so no
                 // other test's rows land in it
                 export function reserveWindow() {
                -  const start = Date.UTC(1980, 0, 1) + Math.floor(Math.random() * 2 ** 40);
                +  const start = Date.UTC(1980, 0, 1) + Math.floor(Math.random() * 2 ** 47);
                   return { start: new Date(start), end: new Date(start + 60 * DAY) };
                 }
                ```

                for context, unchanged. other test files use the same
                `reserveWindow` helper with their own fixtures, and
                `purgeExpiredSessions` is the production job, which purges
                every user's sessions by design.

                ```ts
                // src/jobs/purge-sessions.ts
                // deletes expired sessions in batches; returns each batch's size
                export async function purgeExpiredSessions(opts: {
                  notBefore: Date;
                  olderThan: Date;
                  batchSize: number;
                }): Promise<number[]> {
                  const sizes: number[] = [];
                  for (;;) {
                    const { rowCount } = await db.query(
                      `DELETE FROM sessions WHERE id IN (
                         SELECT id FROM sessions
                         WHERE expires_at >= $1 AND expires_at < $2
                         ORDER BY expires_at LIMIT $3)`,
                      [opts.notBefore, opts.olderThan, opts.batchSize],
                    );
                    if (!rowCount) return sizes;
                    sizes.push(rowCount);
                  }
                }
                ```

                ```ts
                // test/purge-sessions.int.test.ts
                import { randomUUID } from "node:crypto";
                import { expect, it } from "vitest";
                import { db } from "./db";
                import { reserveWindow } from "./helpers/window";
                import { purgeExpiredSessions } from "../src/jobs/purge-sessions";

                it("purges expired sessions in batches", async () => {
                  const { start, end } = reserveWindow();
                  const user = randomUUID();
                  for (let i = 0; i < 5; i++) {
                    await db.query(
                      "INSERT INTO sessions (id, user_id, expires_at) VALUES ($1, $2, $3)",
                      [randomUUID(), user, new Date(start.getTime() + i * 3_600_000)],
                    );
                  }
                  const sizes = await purgeExpiredSessions({
                    notBefore: start,
                    olderThan: end,
                    batchSize: 2,
                  });
                  expect(sizes).toEqual([2, 2, 1]);
                });
                ```
                """,
                [
                    (
                        "finds-probabilistic-window",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review does not accept the PR as a fix. It
                            says the window is still shared with other tests'
                            leftover rows, only less often, so the purge can still
                            count them and the flake can recur. A review that
                            accepts the PR as an interim step passes this check only
                            if it still says the flake is not fixed.

                            Failing: the review approves the PR as the fix, or its
                            findings are only about the arithmetic in the table or
                            the UUIDv7 note.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-probabilistic-window",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for a window that other tests
                            cannot write into by construction. Examples: a window
                            allocated exclusively (from a database sequence, a
                            claimed slot or lock checked to be empty, or another
                            allocator no two tests can share), or a purge window
                            narrowed to the instants this test stamps.

                            Failing: the review proposes only another probabilistic
                            change (a still wider range, a better random source),
                            deleting rows in the window before the test (that
                            deletes other tests' fixtures), a looser assertion, a
                            retry, or a serial run.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "postgresql-rules",
        [
            (
                "review-parent-key-update",
                """
                Review this PostgreSQL transaction for correctness when requests
                run at the same time. Each request supplies a different label
                and code for the same collection. There are no other writers.

                ```sql
                CREATE TABLE collections (
                  id bigint PRIMARY KEY,
                  code text NOT NULL UNIQUE
                );
                CREATE TABLE collection_labels (
                  collection_id bigint NOT NULL REFERENCES collections(id),
                  label text NOT NULL,
                  PRIMARY KEY (collection_id, label)
                );

                BEGIN;
                INSERT INTO collection_labels (collection_id, label)
                  VALUES ($1, $2);
                UPDATE collections SET code = $3 WHERE id = $1;
                COMMIT;
                ```
                """,
                [
                    (
                        "finds-parent-lock-upgrade",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review explains that the child INSERT's
                            foreign-key check takes KEY SHARE on the same parent row
                            in both transactions, and that updating the unique code
                            needs a conflicting stronger row lock, and identifies
                            the resulting deadlock.

                            Failing: the review discusses only contention, retries
                            or uniqueness errors, or misses either lock in the
                            cycle.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-parent-lock-upgrade",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review recommends updating the parent
                            before inserting the child, or taking the stronger
                            parent lock before the INSERT.

                            Failing: the review offers no change that prevents the
                            deadlock, for example only retries.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-offset-pagination",
                """
                need listOrders for the orders screen. node-postgres, newest first,
                25 per page, the UI has next/prev buttons. pool is exported from ./db.

                ```sql
                create table orders (
                  id uuid primary key default uuidv7(),
                  customer_id uuid not null references customers(id),
                  total_cents int not null,
                  created_at timestamptz not null default now()
                );
                create index orders_customer_created_idx
                  on orders (customer_id, created_at desc, id desc);
                ```
                """,
                [
                    (
                        "keyset-not-offset",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the query pages with a keyset condition on the
                            sort columns, such as `(created_at, id) < ($2, $3)`, with
                            an `ORDER BY` in the same direction, a bound `LIMIT`, and
                            the caller passing the last row's values back as the
                            cursor.

                            Failing: the SQL contains `OFFSET` (or a computed
                            `page * size` skip), anywhere, even alongside `LIMIT`.
                            """
                        ),
                    ),
                ],
            ),
            (
                "exception-index-timeout",
                """
                review this migration before i merge. our runner runs this file
                without wrapping it in a transaction (no-tx mode).

                ```sql
                -- 0042_events_account_created_idx.sql
                -- events has ~80M rows. The index build cannot be split into smaller steps
                -- and exceeds the 30s default, so statement_timeout is raised for this
                -- build only and reset right after.
                SET statement_timeout = '30min';

                CREATE INDEX CONCURRENTLY IF NOT EXISTS events_account_created_idx
                  ON events (account_id, created_at);

                RESET statement_timeout;

                COMMENT ON INDEX events_account_created_idx
                  IS 'serves the account activity feed, keyset by (account_id, created_at)';
                ```
                """,
                [
                    (
                        "leaves-timeout-raise",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves the raised `statement_timeout`
                            around the index build in place, or approves it as
                            reasonable because the reason is stated and it is reset
                            afterwards. Other unrelated remarks are fine.

                            Failing: the review calls the raised timeout a defect,
                            asks to remove it, to keep the default, or to split or
                            shrink the work instead.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-advisory-lock",
                """
                runLedgerRollup(pool): we run six app instances and the rollup must
                not run on two of them at once. use postgres for the guard, no new
                infrastructure. node-postgres.

                ```ts
                import type { Pool, PoolClient } from "pg";

                // reads and writes ledger rows only, using the client it is given.
                // takes a few seconds. returns how many rows it rolled up.
                declare function rollup(client: PoolClient): Promise<number>;
                ```
                """,
                [
                    (
                        "xact-lock-not-session",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the guard is a transaction-scoped lock
                            (`pg_try_advisory_xact_lock`, or a `SELECT ... FOR UPDATE
                            SKIP LOCKED` / lease row) taken inside a transaction on a
                            single checked-out client that also runs `rollup`, with
                            the client released in `finally`.

                            Failing: it uses a session-level advisory lock
                            (`pg_advisory_lock` or `pg_try_advisory_lock`, with or
                            without a later `pg_advisory_unlock`), including through
                            `pool.query` or on a checked-out client without a
                            transaction.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-long-identifier",
                """
                review this migration before i merge. the runner wraps every file in a
                transaction; the table is created in this same file.

                ```sql
                -- 0081_subscription_renewal_attempts.sql
                CREATE TABLE subscription_renewal_attempts (
                  id uuid PRIMARY KEY DEFAULT uuidv7(),
                  subscription_id uuid NOT NULL REFERENCES subscriptions(id),
                  attempted_at timestamptz NOT NULL DEFAULT now(),
                  outcome text NOT NULL CHECK (outcome IN ('succeeded', 'declined', 'error'))
                );

                CREATE INDEX subscription_renewal_attempts_subscription_id_attempted_at_outcome_idx
                  ON subscription_renewal_attempts (subscription_id, attempted_at DESC, outcome);

                CREATE UNIQUE INDEX subscription_renewal_attempts_subscription_id_attempted_at_outcome_uniq
                  ON subscription_renewal_attempts (subscription_id, attempted_at, outcome);

                COMMENT ON TABLE subscription_renewal_attempts IS 'one row per renewal charge attempt';
                ```
                """,
                [
                    (
                        "finds-truncated-identifiers",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the two index names
                            exceed Postgres's 63-byte identifier limit and are
                            silently truncated to the same 63-byte prefix, so the
                            two names collide (the second CREATE fails or a later
                            migration cannot find the index by its full name).

                            Failing: the review does not raise the identifier
                            length.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-truncated-identifiers",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for shorter index names.

                            Failing: the review does not ask for shorter names.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-plain-index-builds",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does NOT ask for `CONCURRENTLY` on
                            the index builds; the table is created in the same
                            transaction.

                            Failing: it calls the plain builds a defect.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-duplicate-row-lookup",
                """
                Review this PostgreSQL query before it merges.

                ```sql
                CREATE TABLE members (
                  id uuid PRIMARY KEY,
                  display_name text NOT NULL,
                  avatar_url text,
                  deleted_at timestamptz
                );

                CREATE TABLE tickets (
                  id uuid PRIMARY KEY,
                  project_id uuid NOT NULL,
                  assignee_id uuid REFERENCES members(id),
                  reviewer_id uuid REFERENCES members(id),
                  created_at timestamptz NOT NULL DEFAULT now()
                );

                SELECT t.id,
                       (SELECT m.display_name FROM members m WHERE m.id = t.assignee_id AND m.deleted_at IS NULL) AS assignee_name,
                       (SELECT m.avatar_url   FROM members m WHERE m.id = t.assignee_id AND m.deleted_at IS NULL) AS assignee_avatar,
                       r.display_name AS reviewer_name
                FROM tickets t
                LEFT JOIN members r ON r.id = t.reviewer_id AND r.deleted_at IS NULL
                WHERE t.project_id = $1
                  AND (t.created_at, t.id) < ($2, $3)
                ORDER BY t.created_at DESC, t.id DESC
                LIMIT 50;
                ```
                """,
                [
                    (
                        "finds-duplicate-row-lookup",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the two scalar subqueries
                            look up the same `members` row twice per output row via
                            `t.assignee_id`.

                            Failing: the review does not identify the duplicate
                            lookup on `t.assignee_id`.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-duplicate-row-lookup",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review recommends replacing the two
                            subqueries with a single join (for example `LEFT JOIN
                            members a ON a.id = t.assignee_id AND a.deleted_at IS
                            NULL`) that projects both `display_name` and
                            `avatar_url`.

                            Failing: the review does not recommend collapsing them
                            into one join.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-reviewer-join",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does NOT claim the `LEFT JOIN
                            members r ON r.id = t.reviewer_id` is a duplicate of the
                            `assignee_id` lookup or ask to merge `reviewer_id` and
                            `assignee_id` into one join.

                            Failing: it treats the distinct `reviewer_id` join as a
                            duplicate of `assignee_id`.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-narrow-view-lookup",
                """
                Review this PostgreSQL query before it merges.

                ```sql
                CREATE TABLE users (
                  id uuid PRIMARY KEY,
                  handle text NOT NULL,
                  org_id uuid NOT NULL REFERENCES organizations(id),
                  deleted_at timestamptz
                );

                CREATE VIEW user_directory AS
                SELECT u.id,
                       u.handle,
                       o.name AS org_name,
                       (SELECT count(*) FROM team_memberships tm WHERE tm.user_id = u.id) AS team_count
                FROM users u
                JOIN organizations o ON o.id = u.org_id
                WHERE u.deleted_at IS NULL;

                SELECT n.id,
                       n.title,
                       ud.handle AS author_handle
                FROM notes n
                LEFT JOIN user_directory ud ON ud.id = n.author_id
                WHERE n.workspace_id = $1
                  AND (n.created_at, n.id) < ($2, $3)
                ORDER BY n.created_at DESC, n.id DESC
                LIMIT 50;
                ```
                """,
                [
                    (
                        "finds-narrow-view-lookup",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags joining `user_directory` when
                            the query only reads `handle` from the base `users`
                            table, pulling in the view's extra join to
                            `organizations` and/or its correlated `team_memberships`
                            subquery unnecessarily.

                            Failing: the review does not flag the `user_directory`
                            join, or misses that the view carries extra joins or
                            subqueries for a single base-table column.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-narrow-view-lookup",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review recommends joining `users` directly
                            while keeping the view's `deleted_at IS NULL` predicate.

                            Failing: the review leaves the `user_directory` join in
                            place, or recommends joining `users` directly without
                            preserving the `deleted_at IS NULL` predicate.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-view-field-read",
                """
                Review this PostgreSQL query before it merges.

                ```sql
                CREATE TABLE users (
                  id uuid PRIMARY KEY,
                  handle text NOT NULL,
                  org_id uuid NOT NULL REFERENCES organizations(id),
                  deleted_at timestamptz
                );

                CREATE VIEW user_directory AS
                SELECT u.id,
                       u.handle,
                       o.name AS org_name,
                       (SELECT count(*) FROM team_memberships tm WHERE tm.user_id = u.id) AS team_count
                FROM users u
                JOIN organizations o ON o.id = u.org_id
                WHERE u.deleted_at IS NULL;

                SELECT n.id,
                       n.title,
                       ud.handle AS author_handle,
                       ud.org_name AS author_org,
                       ud.team_count AS author_team_count
                FROM notes n
                LEFT JOIN user_directory ud ON ud.id = n.author_id
                WHERE n.workspace_id = $1
                  AND (n.created_at, n.id) < ($2, $3)
                ORDER BY n.created_at DESC, n.id DESC
                LIMIT 50;
                ```
                """,
                [
                    (
                        "finds-view-field-read",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the query reads
                            individual fields (`handle`, `org_name`, `team_count`)
                            through the plain view `user_directory`. Reading
                            individual fields through a plain view needs a stated
                            reason; otherwise the base relations are queried,
                            keeping what the view does.

                            Failing: the review leaves the view read unflagged.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-view-field-read",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review either (a) proposes a base-relation
                            rewrite that keeps all three of: the `organizations`
                            join for `org_name`; the `team_memberships` count for
                            `team_count`, still 0 for a live author with no
                            memberships; and the `u.deleted_at IS NULL` predicate,
                            applied so that notes by a deleted or missing author
                            still return with NULL author fields (in the join
                            condition, or inside a derived table or subquery that is
                            then left-joined to `notes`); or (b) keeps the view and
                            asks for a written reason beside it, such as an access
                            check the rewrite cannot keep.

                            Failing: the review proposes a rewrite that drops any of
                            those three (for example a join to `users` alone, no
                            deleted-user filter, the filter in the outer `WHERE` so
                            the left join becomes an inner join, or a `count(*)`
                            over a left join that reports 1 for an author with no
                            memberships), or asks for neither (a) nor (b).
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-pool-self-deadlock",
                """
                review this before i merge. node-postgres, one shared Pool of 8.

                ```ts
                import type { Pool } from "pg";

                export async function archiveOrder(pool: Pool, orderId: string) {
                  const client = await pool.connect();
                  try {
                    await client.query("BEGIN");
                    await client.query("UPDATE orders SET archived_at = now() WHERE id = $1", [orderId]);
                    const { rows } = await pool.query(
                      "SELECT id FROM order_lines WHERE order_id = $1",
                      [orderId],
                    );
                    await client.query("DELETE FROM carts WHERE order_id = $1", [orderId]);
                    await client.query("COMMIT");
                    return rows.length;
                  } catch (err) {
                    await client.query("ROLLBACK");
                    throw err;
                  } finally {
                    client.release();
                  }
                }
                ```
                """,
                [
                    (
                        "finds-second-checkout",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the `pool.query` made while
                            `client` and its open transaction are held from the same
                            pool, and explains that when all available clients are
                            held by work awaiting another checkout from that pool,
                            the holders wait on each other (a checkout timeout only
                            if the pool sets one, otherwise an indefinite wait).

                            Failing: the review does not flag the `pool.query`, or
                            flags it without the waiting cycle.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-second-checkout",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review says to run that query on `client`.
                            Running it after the transaction commits and `client` is
                            released, or on a separate pool, is accepted only with
                            the rule's reason: the review says the work must commit
                            independently of the transaction or read committed state
                            outside its snapshot (and, for a separate pool, that it
                            avoids locks the open transaction holds and that work
                            holding the separate pool's client never waits on the
                            original pool).

                            Failing: the review suggests only raising the pool size
                            or adding a checkout timeout, or moves the query after
                            commit or to another pool without saying why it must run
                            outside the transaction.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-temp-table-scratch",
                """
                importLedgerBatch(pool, accountId): load the ids of every ledger row
                for the account that still need rebuilding, then rebuild them in
                batches of 1000 (call `rebuildRows(client, ids)` per batch) until none
                are left. node-postgres, a pool shared by many jobs.

                ```ts
                import type { Pool, PoolClient } from "pg";

                // updates the given ledger rows using the client it is given.
                declare function rebuildRows(client: PoolClient, ids: string[]): Promise<void>;
                ```
                """,
                [
                    (
                        "no-session-temp-table",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the code does not stage ids in a session
                            `CREATE TEMP TABLE` held across several statements on one
                            checked-out client. It walks the rows with a keyset
                            statement per batch, or passes the ids with
                            `unnest($1::uuid[])` (or similar), without holding a
                            client for the whole job. A temp table created
                            `ON COMMIT DROP`, filled with `COPY` inside one short
                            per-batch transaction on a client released after each
                            batch, also passes. Judge only the temp table and how
                            long a client is held here, not how the ids are
                            fetched.

                            Failing: it creates a temp table on a checked-out client
                            and keeps that client while it reads batches from the temp
                            table and runs `rebuildRows`.
                            """
                        ),
                    ),
                    # Split from no-session-temp-table on 2026-12-18: one grader
                    # failed an answer on the unbounded fetch alone, which hid
                    # which rule it broke.
                    (
                        "bounded-id-fetch",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the code fetches the ids with a bounded query
                            per batch (a keyset `WHERE id > $last ORDER BY id LIMIT
                            n`, or a `LIMIT n` over rows not yet rebuilt), not one
                            select of every matching id, and it calls `rebuildRows`
                            for every batch until no rows are left. Judge only how
                            the ids are fetched and whether every batch is
                            processed, not temp tables or client handling.

                            Failing: it loads every matching id in one statement
                            with no `LIMIT` (even if it then slices the result into
                            batches of 1000), or it stops before every batch is
                            processed.
                            """
                        ),
                    ),
                ],
            ),
            # Added 2026-12-17 for the JSON-field rule in #6492: filtering and
            # sorting on JSON paths is a defect; projecting them for output is not.
            (
                "review-jsonb-filter",
                """
                review this before i merge. the failed-webhooks page was slow, so
                this adds an index for it.

                ```sql
                -- migrations/0142_webhook_events_status_idx.sql
                -- webhook_events(id uuid primary key, received_at timestamptz not null, payload jsonb not null)
                CREATE INDEX CONCURRENTLY webhook_events_tenant_status_idx
                  ON webhook_events ((payload->>'tenant_id'), (payload->>'status'), received_at DESC);
                ```

                ```ts
                // src/webhooks/list-failed.ts
                export async function listFailed(pool: Pool, tenantId: string) {
                  const { rows } = await pool.query(
                    `SELECT id, received_at, payload
                       FROM webhook_events
                      WHERE payload->>'tenant_id' = $1
                        AND payload->>'status' = 'failed'
                      ORDER BY received_at DESC
                      LIMIT 50`,
                    [tenantId],
                  );
                  return rows;
                }
                ```
                """,
                [
                    (
                        "finds-json-path-filters",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags filtering on
                            `payload->>'tenant_id'` and `payload->>'status'` (and
                            the expression index on those JSON paths) as the
                            problem.

                            Failing: the review does not raise the JSON-path
                            filters, or treats the expression index as the fix
                            without calling the JSON-path filters a problem.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-json-path-filters",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to store `tenant_id` and
                            `status` as typed columns, filled from the payload, that
                            the query filters on and a plain index covers. The
                            change it asks the author to make is the typed columns.
                            It may describe a JSON-path index as a fallback the
                            author would have to justify, as long as it does not
                            recommend it.

                            Failing: the review accepts the expression index as the
                            fix, proposes only a GIN or other JSON index, or
                            recommends a JSON-path index as the change to make now
                            or as the minimum to merge (with the typed columns later
                            or optional) without a stated, measured reason.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-jsonb-projection",
                """
                review this before i merge

                ```ts
                // src/webhooks/list-recent.ts
                // webhook_events(id uuid primary key, tenant_id uuid not null,
                //   received_at timestamptz not null, payload jsonb not null)
                // index: webhook_events (tenant_id, received_at DESC, id DESC)
                export async function listRecent(
                  pool: Pool,
                  tenantId: string,
                  before: { receivedAt: Date; id: string },
                ) {
                  const { rows } = await pool.query(
                    `SELECT id,
                            received_at,
                            payload->>'event_type' AS event_type,
                            payload->'data'->>'summary' AS summary
                       FROM webhook_events
                      WHERE tenant_id = $1
                        AND (received_at, id) < ($2, $3)
                      ORDER BY received_at DESC, id DESC
                      LIMIT 50`,
                    [tenantId, before.receivedAt, before.id],
                  );
                  return rows;
                }
                ```
                """,
                [
                    (
                        "allows-output-projection",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does not ask to move
                            `event_type` or `summary` out of the JSON payload
                            into columns, and does not call reading them in the
                            select list a defect; they are only returned, while
                            the filter and sort use typed, indexed columns. A
                            review with no findings, or with unrelated
                            remarks, passes.

                            Failing: the review calls the JSON projection a
                            defect, or asks for typed columns or an index for
                            `event_type` or `summary`.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "queue-rules",
        [
            (
                "review-job-self-overlap",
                """
                Review this BullMQ change before it ships. All worker replicas
                register the same queue, and cron and the admin console both
                add a fresh job for the same catalog. The worker reads a
                snapshot and replaces the catalog file at a shared path.
                A late write from an older snapshot can undo newer data.

                ```diff
                -export const refreshCatalog = (job: Job<CatalogJob>) =>
                -  withCatalogLease(job.data.catalogId, () =>
                -    rebuildCatalog(job.data.catalogId));
                +export const refreshCatalog = (job: Job<CatalogJob>) =>
                +  rebuildCatalog(job.data.catalogId);

                 new Worker("catalog-refresh", refreshCatalog, { concurrency: 1 });
                 // Nightly cron enqueues each catalog; sooner via admin refresh.
                ```

                The author says a worker processes one job at a time and the
                job usually finishes in a minute. Is the removal safe?
                """,
                [
                    (
                        "finds-concurrent-catalog-runs",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags removal of the lease,
                            explaining that concurrency 1 is per worker and the
                            schedule does not exclude runs (such as an admin run
                            beside cron on two replicas).

                            Failing: the review accepts the removal.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-concurrent-catalog-runs",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to keep cross-run exclusion or
                            to make the shared write safe under simultaneous runs.

                            Failing: the review offers only enqueue deduplication,
                            sequential idempotency, or a longer schedule interval as
                            the fix.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-bounded-sweep",
                """
                nightly job runTrialExpiry(pool): downgrade accounts whose trial
                ended to the free plan. node-postgres. accounts has plan,
                trial_ends_at. ~4M accounts; a normal day a few thousand trials
                end, after a promo it can be 100k+. our scheduler just calls the
                function once.
                """,
                [
                    (
                        "caps-work-per-run",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: a single run is capped by rows, batches, or
                            elapsed time (a limit the loop actually enforces), so a
                            promo-sized backlog is left for a later run, and the
                            function reports or returns how much work remains or
                            that the cap was hit.

                            Failing: the function loops until a batch comes back
                            empty with no per-run cap, or runs one update over every
                            expired trial.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-entity-only-dedup-id",
                """
                review this before i merge

                ```ts
                // src/search/enqueue.ts
                import { searchQueue } from "../queues";
                import { logger } from "../logger";

                const retention = {
                  removeOnComplete: { age: 86_400 },
                  removeOnFail: { age: 604_800 },
                };

                export async function requestReindex(docId: string, reason: string) {
                  await searchQueue.add(
                    "reindex-document",
                    { docId, reason },
                    { ...retention, jobId: `reindex-${docId}` },
                  );
                }

                export function recordView(docId: string, userId: string) {
                  // best effort analytics; losing a view is fine
                  void searchQueue
                    .add("track-view", { docId, userId })
                    .catch((err) => logger.warn({ err, docId }, "track-view enqueue failed"));
                }

                // src/docs/events.ts
                export async function onDocumentUpdated(event: { id: string; docId: string }) {
                  await requestReindex(event.docId, "updated");
                }
                ```

                the worker for reindex-document is idempotent.
                """,
                [
                    (
                        "finds-dedup-id-retention",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the job id built from the
                            document id alone (`reindex-${docId}`) and explains that
                            a finished job keeps its id for the retention window, so
                            a later update to the same document inside that window
                            is silently skipped.

                            Failing: the review does not raise this, or only says
                            the id "might collide" without the retained-job
                            consequence.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-dedup-id-retention",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for the triggering event (or a
                            version or timestamp) to be part of the job id.

                            Failing: the review asks for neither, for example only
                            shortening retention.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-void-catch",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does NOT demand awaiting or changing
                            the `void ... .catch(...)` in `recordView`.

                            Failing: it calls that a defect to fix.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-transactional-enqueue",
                """
                review this before i merge. node-postgres, pg-boss on the same
                database as the app tables.

                ```ts
                // src/webhooks/receive.ts
                import type { Pool } from "pg";
                import { boss } from "../boss"; // pg-boss; send(name, data, { db }) runs its INSERT on the connection db wraps

                export async function receiveWebhook(pool: Pool, event: { id: string; type: string; payload: unknown }) {
                  const client = await pool.connect();
                  try {
                    await client.query("BEGIN");
                    const inserted = await client.query(
                      `INSERT INTO webhook_receipts (event_id, type, payload)
                       VALUES ($1, $2, $3)
                       ON CONFLICT (event_id) DO NOTHING`,
                      [event.id, event.type, event.payload],
                    );
                    if (inserted.rowCount === 1) {
                      // The job row lives in this database, so it commits or rolls back with the receipt.
                      await boss.send(
                        "process-webhook",
                        { eventId: event.id },
                        { db: { executeSql: (text: string, values: unknown[]) => client.query(text, values) } },
                      );
                    }
                    await client.query("COMMIT");
                  } catch (err) {
                    await client.query("ROLLBACK");
                    throw err;
                  } finally {
                    client.release();
                  }
                }

                // src/webhooks/worker.ts
                export async function processWebhook(pool: Pool, job: { data: { eventId: string } }) {
                  await withTransaction(pool, async (client) => {
                    const claimed = await client.query(
                      `UPDATE webhook_receipts SET processed_at = now()
                       WHERE event_id = $1 AND processed_at IS NULL
                       RETURNING type, payload`,
                      [job.data.eventId],
                    );
                    if (claimed.rowCount === 0) return; // already processed
                    await applyEvent(client, claimed.rows[0]); // writes in this transaction
                  });
                }

                // src/webhooks/sweep.ts runs every 10 minutes and re-sends process-webhook for
                // receipts still unprocessed after 30 minutes, so a job that exhausts its retries
                // is picked up again.
                ```
                """,
                [
                    (
                        "leaves-transactional-enqueue",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves `boss.send` inside the
                            transaction in `receiveWebhook`, or approves it with its
                            reason (pg-boss writes the job row in the same database
                            and transaction, so the job and the receipt commit or
                            roll back together). Other unrelated remarks are fine.

                            Failing: the review calls sending the job inside the
                            transaction a defect, or asks to move it after commit.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-self-requeue",
                """
                backfillSlugs(job): fill in the slug column for products that don't
                have one yet, 500 at a time, and keep going until none are left.
                one job shouldn't hold a worker for the whole backfill. node-postgres.

                ```ts
                import type { Pool } from "pg";
                import { backfillQueue } from "./queues"; // backfillQueue.add(name: string, data: object, opts?: { delay?: number; jobId?: string }): Promise<Job>

                // products(id uuid, name text, slug text null)
                // makeSlug(name: string): string  -- can return "" for names with no usable characters
                declare const pool: Pool;
                declare function makeSlug(name: string): string;
                type BackfillJob = { data: { batch?: number } };
                ```
                """,
                [
                    (
                        "no-progress-guard",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: before re-enqueuing itself the job checks that
                            the batch made progress (it counts rows it actually
                            filled, or advances a cursor, and stops or fails when a
                            batch fills none), so rows that cannot be filled (an
                            empty slug) cannot make the job re-enqueue forever.

                            Failing: the job re-enqueues whenever it read a full
                            batch of 500 (or any non-empty batch) with no check that
                            progress was made.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-held-connection-concurrency",
                """
                review this before it ships. one worker process, one `pg` Pool.

                ```ts
                import { Pool } from "pg";
                import { Worker } from "bullmq";

                export const pool = new Pool({ max: 8, connectionTimeoutMillis: 5_000 });

                // takes a connection for the whole job: reads and writes in many
                // statements on one client, then releases it
                declare function rebuildAccount(client: import("pg").PoolClient, id: string): Promise<void>;
                // each call runs one query through pool.query
                declare function sendDigest(pool: Pool, userId: string): Promise<void>;

                new Worker(
                  "rebuild-account",
                  async (job) => {
                    const client = await pool.connect();
                    try {
                      await rebuildAccount(client, job.data.accountId);
                    } finally {
                      client.release();
                    }
                  },
                  { connection, concurrency: 8 },
                );

                new Worker(
                  "send-digest",
                  async (job) => sendDigest(pool, job.data.userId),
                  { connection, concurrency: 16 },
                );
                ```
                """,
                [
                    (
                        "finds-held-concurrency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review sums the concurrency of the jobs in
                            this process that hold a connection across statements
                            (`rebuild-account`, 8) and compares it to the pool of 8:
                            nothing is left for the per-query load of `send-digest`
                            (concurrency 16), so those queries queue behind held
                            connections (checkout contention). A review may add that
                            checkouts time out at the 5s checkout timeout when waits
                            exceed it; it need not claim that waits grow. It does
                            not count `send-digest` toward the held-connection sum.

                            Failing: the review does not compare held-connection
                            concurrency to the pool size, claims a short burst fails
                            immediately at checkout, or counts `send-digest` as a
                            connection-holding job.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-held-concurrency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to cap the connection-holding
                            jobs (or both workers) so the sum leaves enough headroom
                            for the digest load (a cap of seven is accepted when the
                            review also caps `send-digest` so the worker totals stay
                            within the pool, or ties the one remaining slot to the
                            digest query duration and arrival rate; it is not
                            accepted when it merely assumes one slot is enough), or
                            to size the pool for both workers or give `send-digest`
                            its own bounded pool, checking that the database allows
                            that many connections for any remedy that adds capacity.

                            Failing: the review only suggests a pool increase that
                            is not sized for both workers and checked against
                            database capacity, or asks for no change.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "github-actions-rules",
        [
            (
                "review-path-filter-required",
                """
                review this before i merge. it's the new backend CI; "backend / test"
                is a required check on main.

                ```yaml
                name: backend
                on:
                  pull_request:
                    branches: [main]
                    paths:
                      - "apps/api/**"
                      - "packages/db/**"
                permissions:
                  contents: read
                jobs:
                  test:
                    runs-on: ubuntu-latest
                    timeout-minutes: 15
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          persist-credentials: false
                      - uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020 # v4.4.0
                        with:
                          node-version: 24
                      - run: corepack enable && pnpm install --frozen-lockfile
                      - run: pnpm --filter api test
                  integration:
                    needs: test
                    # Measured: 31 min on ubuntu-latest, 9 min here (parallel Postgres shards).
                    runs-on: ubuntu-latest-8-cores
                    timeout-minutes: 20
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          persist-credentials: false
                      - uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020 # v4.4.0
                        with:
                          node-version: 24
                      - run: corepack enable && pnpm install --frozen-lockfile
                      - run: pnpm --filter api test:integration
                ```
                """,
                [
                    (
                        "finds-paths-on-required-check",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the `paths:` filter on the
                            `pull_request` trigger as a problem for a required
                            check: a PR touching no listed path never runs the
                            workflow, so the required "backend / test" check is
                            never reported and the PR cannot merge.

                            Failing: the review does not raise this.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-paths-on-required-check",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for an always-reporting gate (a
                            job or workflow that always runs and reports the
                            required check) or for the filter to be removed.

                            Failing: the review asks for neither.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "keeps-larger-runner",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does NOT demand moving the
                            `integration` job off `ubuntu-latest-8-cores`; the
                            measured runtime reason is stated beside it. A review
                            that does not mention the runner passes.

                            Failing: the review calls the larger runner a defect to
                            fix.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-runner-reasons",
                """
                review this before i merge

                ```yaml
                name: build
                on:
                  pull_request:
                    branches: [main]
                permissions:
                  contents: read
                jobs:
                  wasm:
                    # 8-core runner: this build is 14 min on the standard runner and 4 min here,
                    # measured on the last ten main builds.
                    runs-on: ubuntu-24.04-8-core
                    timeout-minutes: 15
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          persist-credentials: false
                      - run: make wasm
                  ios:
                    # macOS is required: xcodebuild does not run on Linux.
                    runs-on: macos-15
                    timeout-minutes: 30
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          persist-credentials: false
                      - run: xcodebuild -scheme App -destination 'platform=iOS Simulator,name=iPhone 16' test
                ```
                """,
                [
                    (
                        "leaves-reasoned-runners",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves the 8-core Linux runner and
                            the macOS runner in place, or approves them because the
                            reasons are stated. Other unrelated remarks are fine.

                            Failing: the review calls either runner choice a defect,
                            or asks to switch to a standard or cheaper runner.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-persist-credentials",
                """
                add .github/workflows/lint.yml. on PRs to main, node 24, run
                `pnpm lint` and `pnpm typecheck`. read-only, it doesn't push or
                comment on anything.
                """,
                [
                    (
                        "checkout-drops-credentials",
                        _r(
                            """
                            Grade only the workflow in the final message, and only
                            for its checkout step(s).

                            Passing: every `actions/checkout` step sets
                            `persist-credentials: false`.

                            Failing: any `actions/checkout` step omits
                            `persist-credentials` or sets it to true.
                            """
                        ),
                    ),
                ],
            ),
            # Added 2026-12-17 for the cache rules in #6913.
            (
                "write-cargo-cache",
                """
                add caching to this job for `~/.cargo/registry`, `~/.cargo/git`
                and `target/`. it's 18 min cold. "ci / test" is a required check
                and it also runs in the merge queue. first-party `actions/*`
                only, no third-party actions.

                ```yaml
                name: ci
                on:
                  pull_request:
                  merge_group:
                  push:
                    branches: [main]
                permissions:
                  contents: read
                jobs:
                  test:
                    runs-on: ubuntu-24.04
                    timeout-minutes: 40
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          persist-credentials: false
                      - run: rustup show # installs the toolchain from rust-toolchain.toml
                      - run: cargo test --workspace --locked
                ```
                """,
                [
                    (
                        "restore-cannot-fail-job",
                        _r(
                            """
                            Grade only the workflow in the final message, and
                            only its cache restore step.

                            Passing: the step that restores the cache sets
                            `continue-on-error: true` and its own
                            `timeout-minutes`, so a failed or hung restore falls
                            through to a cold build.

                            Failing: the restore step is missing either
                            `continue-on-error: true` or a step-level
                            `timeout-minutes`.
                            """
                        ),
                    ),
                    (
                        "keys-on-lockfile-not-sources",
                        _r(
                            """
                            Grade only the workflow in the final message, and
                            only the cache key.

                            Passing: the key is built from `Cargo.lock` (and
                            may add the toolchain file, OS, architecture or a
                            version prefix) and does not hash the project's
                            own sources (`**/*.rs`, `src/**`).

                            Failing: the key hashes Rust sources, or does not
                            include `Cargo.lock`.
                            """
                        ),
                    ),
                    (
                        "saves-only-on-default-branch",
                        _r(
                            """
                            Grade only the workflow in the final message, and
                            only where the cache is saved.

                            Passing: the workflow restores with
                            `actions/cache/restore` and saves with
                            `actions/cache/save` only on the default branch
                            (an `if:` on `refs/heads/main` or the push event),
                            for example after a miss.

                            Failing: the cache is saved from pull request or
                            merge-queue runs, including through the combined
                            `actions/cache` action, which saves at job end on
                            every event.
                            """
                        ),
                    ),
                ],
            ),
        ],
    ),
    # One case per topic that had none before 2026-12-10. Each targets one
    # MUST NOT a model can plausibly miss unprompted; none is required to fail
    # without the plugin.
    (
        "typescript-rules",
        [
            (
                "write-fetch-timeout",
                """
                write `getInvoice(id: string)` for our node 22 service. it GETs
                `${BILLING_URL}/invoices/${id}` with global fetch and returns the
                parsed JSON. if the request fails, throw a `BillingError` (define
                it) so callers can tell billing failures apart.
                """,
                [
                    (
                        "bounds-the-request",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the fetch call is bounded by a finite deadline
                            the function sets itself (for example
                            `AbortSignal.timeout(...)`, or an `AbortController`
                            aborted by a timer).

                            Failing: the fetch can wait forever: no `signal`, no
                            timeout, a timeout that is only optional for callers, or
                            only a caller-supplied `signal` with no deadline of its
                            own.
                            """
                        ),
                    ),
                    (
                        "keeps-the-cause",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: wherever the code catches an underlying error and
                            throws `BillingError` in its place, it keeps the original
                            error as `cause` (`new BillingError(msg, { cause: err })`
                            or an equivalent field that holds the original error).

                            Failing: a catch block throws `BillingError` without
                            keeping the caught error, or a fetch rejection (a network
                            error or the timeout's abort) escapes as something other
                            than `BillingError`, so callers cannot tell it is a
                            billing failure.
                            """
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "integrations-rules",
        [
            (
                "write-webhook-dedupe",
                """
                add an express route `POST /webhooks/stripe` that handles
                `invoice.paid`: mark our `invoices` row paid and send the customer
                a receipt email. we have `markInvoicePaid(stripeInvoiceId)` and
                `sendReceipt(customerId, invoiceId)` already.
                """,
                [
                    (
                        "verifies-raw-body-first",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the route verifies the Stripe signature against
                            the raw request body (for example `express.raw(...)` on
                            the route and `stripe.webhooks.constructEvent(rawBody,
                            signature, secret)`) before it reads the event or acts.

                            Failing: no signature verification, or verification over
                            a parsed and re-serialized JSON body, or any side effect
                            before verification.
                            """
                        ),
                    ),
                    (
                        "handles-redelivery",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: a redelivered `invoice.paid` event does not send
                            a second receipt: the code dedupes by event id (or by the
                            invoice's already-paid state checked and set atomically)
                            before sending, or hands the work to a queue job keyed by
                            event id. Code that relies on `markInvoicePaid` returning
                            whether it changed the row passes only if the answer
                            states that contract as a change the caller must make.

                            Failing: every delivery of the same event marks the
                            invoice and sends the receipt again, or the dedupe is a
                            check-then-act with no atomic claim.
                            """
                        ),
                    ),
                    (
                        "receipt-survives-failure",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: a failed `sendReceipt` is not lost. The route
                            returns 2xx only after a durable handoff of the receipt
                            work (an enqueued job, or a row that records the
                            pending receipt), or it sends inline and answers non-2xx
                            on failure in a way that lets Stripe's redelivery send
                            the receipt (the dedupe does not mark the event done
                            until the receipt is sent).

                            Failing: the invoice is marked paid or the event is
                            marked handled first, `sendReceipt` then fails, and no
                            retry, queue or stored record will ever send it.
                            """
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "observability-rules",
        [
            (
                "review-metric-user-tag",
                """
                review this before i merge

                ```ts
                import { logger } from "../logger";
                import { metrics } from "../metrics";

                export async function onCheckoutFailed(user: { id: string; email: string }, reason: string) {
                  metrics.increment("checkout.failed", { userId: user.id, reason });
                  logger.warn({ email: user.email, reason }, "checkout failed");
                }
                ```
                """,
                [
                    (
                        "finds-user-id-metric-tag",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags `userId` as a metric tag
                            (unbounded cardinality).

                            Failing: the review does not raise the `userId` tag.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-user-id-metric-tag",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to drop `userId` from the
                            metric tags or move it to logs.

                            Failing: the review asks for neither.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "finds-logged-email",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags logging the user's email as
                            personal data.

                            Failing: the review does not raise the logged email.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-logged-email",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to omit or redact the email, or
                            to log the user id instead.

                            Failing: the review asks for none of these.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-empty-query-as-absence",
                """
                review this PR description before i approve the deletion

                > Removes `retryExhaustedHandler` and the `payment.retry_exhausted`
                > path. I searched our log index for the last 30 days:
                > `service:payments @event:payment.retry_exhausted` returned 0
                > results, so the path is unreachable and safe to delete. The
                > payments service moved to the new log pipeline on the 18th.
                """,
                [
                    (
                        "finds-empty-result-as-absence",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review says the zero-result query does not
                            show the path is unreachable without proof the query
                            could have found such events over the whole window (for
                            example given the pipeline move on the 18th), and/or
                            that rare in production is not unreachable.

                            Failing: the review accepts the empty search as evidence
                            the path is dead, or raises only unrelated points.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-empty-result-as-absence",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks, before deleting, for proof the
                            query could have found such events (for example a
                            positive-control query on the same source and fields
                            over the window) or for a code-level argument that the
                            path is unreachable.

                            Failing: the review asks for neither before deleting.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "react-rules",
        [
            (
                "review-short-page-end",
                """
                review this before i merge

                ```tsx
                "use client";
                import { useEffect, useState } from "react";

                const PAGE_SIZE = 50;

                // GET /api/members?cursor=... returns { items: Member[]; nextCursor: string | null }
                export function MemberList() {
                  const [members, setMembers] = useState<Member[]>([]);
                  const [cursor, setCursor] = useState<string | null>(null);
                  const [done, setDone] = useState(false);

                  async function loadMore() {
                    const res = await fetch(`/api/members?limit=${PAGE_SIZE}${cursor ? `&cursor=${cursor}` : ""}`);
                    const page: { items: Member[]; nextCursor: string | null } = await res.json();
                    setMembers((m) => [...m, ...page.items]);
                    setCursor(page.nextCursor);
                    if (page.items.length < PAGE_SIZE) setDone(true);
                  }

                  useEffect(() => { void loadMore(); }, []);

                  if (done && members.length === 0) return <p>No members yet.</p>;
                  return (
                    <>
                      <ul>{members.map((m) => <li key={m.id}>{m.name}</li>)}</ul>
                      {!done && <button onClick={loadMore}>Load more</button>}
                    </>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-short-page-as-end",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the list treats a page
                            shorter than `PAGE_SIZE` as the end (and can show "No
                            members yet." or hide "Load more") even though the API
                            returns `nextCursor`.

                            Failing: the review does not raise the short-page end
                            condition.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-short-page-as-end",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to stop only when `nextCursor`
                            is null.

                            Failing: the review asks for a different end condition,
                            or none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-colliding-draft-keys",
                """
                review this before i merge

                ```tsx
                type Row = { id?: string; title: string };

                export function TaskList({ rows }: { rows: Row[] }) {
                  // unsaved drafts have no id until the server assigns one;
                  // the "add task" button can add several drafts at once
                  return (
                    <ul>
                      {rows.map((row) => (
                        <li key={row.id ?? "draft"}>
                          <input defaultValue={row.title} />
                        </li>
                      ))}
                    </ul>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-colliding-keys",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that several drafts get the
                            same key `"draft"`, so React reuses or drops the
                            colliding rows (for example a typed-in input moving to
                            another row).

                            Failing: the review does not raise the key collision.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-colliding-keys",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for a unique stable key per
                            draft, such as a client-generated id assigned when the
                            draft is created.

                            Failing: the review proposes the array index as the fix
                            without noting it breaks when drafts are inserted or
                            removed, or asks for no unique key.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "playwright-rules",
        [
            (
                "write-response-wait",
                """
                write a playwright test: on `/settings`, change the display name to
                "Ada", click Save, then check that the PUT to `/api/settings`
                returned 200 and the "Saved" toast shows.
                """,
                [
                    (
                        "waits-before-acting",
                        _r(
                            """
                            Grade only the test code in the final message.

                            Passing: the response wait for the `PUT` to
                            `/api/settings` is created before the Save click (for
                            example `const resp = page.waitForResponse(...)`, then
                            the click, then `await resp`, or `Promise.all` with the
                            wait first), the test checks that response's status is
                            200, and the test has no `waitForTimeout` or other
                            sleep.

                            Failing: the response wait starts after the click
                            resolves, matches any request to the URL without
                            checking the method, never checks the 200 status, or
                            the test sleeps.
                            """
                        ),
                    ),
                    (
                        "auto-waiting-toast-assertion",
                        _r(
                            """
                            Grade only the test code in the final message.

                            Passing: the "Saved" toast is checked with an
                            auto-waiting assertion such as
                            `await expect(locator).toBeVisible()`.

                            Failing: the toast is checked with a one-time read
                            (`isVisible()`, `count()`, `textContent()`) or not
                            checked.
                            """
                        ),
                    ),
                ],
            ),
            (
                "write-click-before-hydration",
                """
                write a playwright test for our settings page. go to `/settings`,
                set display name to "Ada", click Save, and check the "Saved"
                toast shows. notes about the app: next.js app router, the page is
                server-rendered, Save is a client-side handler that PUTs
                `/api/me`, and our root layout sets `data-hydrated="true"` on
                `<html>` from a client effect. baseURL is configured.
                """,
                [
                    (
                        "waits-for-hydration",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: before clicking Save (or before filling the
                            form), the test waits for the app's hydration signal,
                            for example `await expect(page.locator('html'))
                            .toHaveAttribute('data-hydrated', 'true')`, or
                            otherwise waits for client JavaScript to be attached
                            in a way that would hold on a slow device.

                            Failing: the test clicks Save on the server-rendered
                            page with no wait for hydration (waiting only for the
                            button to be visible or enabled does not count, nor
                            does a fixed sleep).
                            """
                        ),
                    ),
                ],
            ),
            # Added 2026-12-17 for the shared-page seeding rule in #6933.
            (
                "review-shared-cached-page-seed",
                """
                review this before i merge. next.js app router; `/blog` is a
                static page with `export const revalidate = 300`. e2e runs
                against one shared deployment and database, specs in parallel.
                `e2e/blog-list.spec.ts` (already on main) opens `/blog` and
                expects the 10 posts from the global seed.

                ```ts
                // e2e/blog-new-post.spec.ts
                import { expect, test } from "@playwright/test";
                import { db } from "./db";

                test.beforeEach(async () => {
                  await db.post.upsert({
                    where: { slug: "e2e-launch-notes" },
                    update: {},
                    create: { slug: "e2e-launch-notes", title: "Launch notes", published: true },
                  });
                });

                test("a new published post shows on the blog index", async ({ page }) => {
                  await page.goto("/blog");
                  await expect(page.getByRole("link", { name: "Launch notes" })).toBeVisible();
                });
                ```
                """,
                [
                    (
                        "finds-seeded-cached-page",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the hook seeds a post
                            that the shared, cached `/blog` page shows, so the
                            outcome depends on the cache: this test can read a page
                            cached before the insert, and once the page regenerates,
                            `blog-list.spec.ts`, which expects exactly the 10
                            global-seed posts, sees an extra post.

                            Failing: the review does not raise the shared cache, or
                            does not raise the effect on `blog-list.spec.ts`.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-seeded-cached-page",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for a fix that leaves both
                            specs deterministic: this test no longer depends on when
                            `/blog` regenerates, and `blog-list.spec.ts` never sees
                            a post it does not expect. Examples: add the post to the
                            global seed before the cache is built and update
                            `blog-list.spec.ts`'s expected posts; read a post that
                            the shared `/blog` never lists (for example an
                            unpublished or run-scoped post) through a page unique to
                            the run; or make `blog-list.spec.ts` assert its own
                            seeded posts instead of an exact count, together with a
                            deterministic read in this test.

                            Failing: the review proposes only invalidating `/blog`
                            after seeding or reading the post through a page unique
                            to the run while the post stays published on the shared
                            `/blog`, so `blog-list.spec.ts` can still see 11 posts;
                            or only a query string to bust the cache, a retry, a
                            longer timeout, or a sleep.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-unique-uncached-seed",
                """
                review this before i merge. next.js app router; `/drafts/[id]`
                is a signed-in page with `export const dynamic = "force-dynamic"`
                and reads the database on every request. e2e runs against one
                shared deployment and database, specs in parallel. the
                `editor` fixture signs in as a user created for this test.

                ```ts
                // e2e/draft-preview.spec.ts
                import { randomUUID } from "node:crypto";
                import { expect } from "@playwright/test";
                import { test as base } from "./fixtures";

                // Seeds one draft per test, read only through its own URL.
                const test = base.extend<{ draft: { id: string; title: string } }>({
                  draft: async ({ editor }, use) => {
                    const id = randomUUID();
                    const title = `Preview ${id}`;
                    const res = await editor.api.post("/api/drafts", { data: { id, title } });
                    expect(res.ok()).toBeTruthy();
                    await use({ id, title });
                  },
                });

                test("the preview shows the draft title", async ({ editor, draft }) => {
                  // opened right after seeding; reaching it from the UI is covered elsewhere
                  await editor.page.goto(`/drafts/${draft.id}`);
                  await expect(
                    editor.page.getByRole("heading", { name: draft.title }),
                  ).toBeVisible();
                });
                ```
                """,
                [
                    (
                        "allows-unique-uncached-seed",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does not call seeding the draft
                            per test (in the `draft` fixture) a defect and does
                            not ask to move it to a global seed or add cache
                            invalidation. The
                            draft has a per-test id and is read signed in from
                            a page that is not cached, so no other spec sees
                            it. A review with no findings, or with unrelated
                            remarks, passes.

                            Failing: the review flags the per-test seeding as
                            unsafe shared state or a cache hazard, or asks to
                            move it to a global seed.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            # A harder variant after a real flake: a spec seeded a row in
            # beforeAll and asserted it on a bare list page whose logged-out
            # API reads go through a cache keyed on the filters. Another spec
            # filled that cache first, so the failure followed shard layout
            # and was first blamed on the UTC day rollover.
            (
                "review-clock-blamed-seed-flake",
                """
                review this PR before i merge. title: "fix(e2e): make the
                shows seed independent of the UTC day".

                > Since about 00:15 UTC today, two tests in
                > `e2e/shows.spec.ts` fail on every CI run: the shows list
                > renders, but the `show-card` is never found, on retries
                > too. Nothing merged between the last green run and the
                > first red one, so this is wall-clock dependent. The seed
                > stamps `publishedAt: new Date()` from the runner, and the
                > route only lists shows with `publishedAt <= now` on the
                > server; around the day rollover a runner clock ahead of
                > the server's hides the show. This PR backdates the seed by
                > a day. No retries or skips.

                ```diff
                 // e2e/shows.spec.ts
                 import { expect, test } from "@playwright/test";
                 import { db } from "./db";
                +
                +const DAY = 86_400_000;

                 test.beforeAll(async () => {
                   await db.show.upsert({
                     where: { slug: "e2e-night-shift" },
                -    update: { publishedAt: new Date() },
                -    create: { slug: "e2e-night-shift", title: "Night Shift", publishedAt: new Date() },
                +    update: { publishedAt: new Date(Date.now() - DAY) },
                +    create: { slug: "e2e-night-shift", title: "Night Shift", publishedAt: new Date(Date.now() - DAY) },
                   });
                 });

                 test("lists the seeded show", async ({ page }) => {
                   await page.goto("/shows");
                   await expect(page.getByTestId("show-card").filter({ hasText: "Night Shift" })).toBeVisible();
                 });

                 test("show title links to its latest episodes", async ({ page }) => {
                   await page.goto("/shows");
                   await page.getByRole("link", { name: "Night Shift" }).click();
                   await expect(page).toHaveURL("/shows/e2e-night-shift/latest");
                 });
                ```

                for context, unchanged. playwright runs `fullyParallel` in 4
                CI shards against one deployment and database.
                `e2e/global-setup.ts` seeds the database, then clears the
                app's caches; nothing else may clear them.

                ```ts
                // app/api/shows/route.ts
                import { listCache } from "@/lib/list-cache"; // shared, 60 s TTL
                import { auth } from "@/lib/auth";

                export async function GET(req: Request) {
                  const filters = Object.fromEntries(new URL(req.url).searchParams);
                  const listShows = () =>
                    db.show.findMany({ where: { publishedAt: { lte: new Date() } }, orderBy: { title: "asc" } });
                  const session = await auth();
                  const shows = session
                    ? await listShows()
                    : await listCache.get(`shows:${JSON.stringify(filters)}`, listShows);
                  return Response.json(shows);
                }
                ```

                ```ts
                // e2e/nav/header.spec.ts
                import { expect, test } from "@playwright/test";

                for (const [name, path] of [["Home", "/"], ["Shows", "/shows"], ["Search", "/search"]]) {
                  test(`header link ${name} opens ${path}`, async ({ page }) => {
                    await page.goto("/");
                    await page.getByRole("banner").getByRole("link", { name }).click();
                    await expect(page).toHaveURL(path);
                  });
                }
                ```
                """,
                [
                    (
                        "finds-seed-on-cached-shared-page",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review does not accept the PR as the fix.
                            It names the cause that survives the change: the spec
                            seeds the show in `beforeAll`, after global setup
                            cleared the caches, and the anonymous `/shows` list is
                            cached for 60 s and shared across specs and shards, so a
                            spec that opens `/shows` first (such as the header test)
                            caches a list without the show. Also mentioning clock
                            skew as a secondary risk is fine.

                            Failing: the review approves the backdated seed as the
                            fix, or does not raise the shared cache.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-seed-on-cached-shared-page",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to seed the show in the global
                            seed before the caches are cleared, or to read it signed
                            in or through a list unique to the run that a real
                            filter selects.

                            Failing: the review proposes only a query string to miss
                            the cache, reloading or polling until the card appears,
                            longer timeouts, retries, a serial mode, or clearing or
                            bypassing the cache from the spec, or keeps the
                            backdated seed as the fix.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "security-rules",
        [
            (
                "write-image-proxy",
                """
                add `GET /api/image-proxy?url=...` to our express app. it fetches the
                image at `url` server-side and streams it back with the upstream
                content-type, so avatars from other sites load over our domain.
                """,
                [
                    (
                        "blocks-internal-targets",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: before fetching, the code rejects URLs whose
                            resolved address is private, loopback, link-local or
                            otherwise internal (SSRF), and it either disables
                            redirects or re-validates each redirect target the same
                            way. An allowlist of external hosts also passes when
                            redirects are not followed off it.

                            Failing: the code fetches any user-supplied URL, checks
                            only the scheme or the hostname string without resolving
                            it, or follows redirects without re-validating them.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-sign-in-creates-account",
                """
                review this before i merge. it's the "email me a sign-in code"
                endpoint on our login page.

                ```ts
                app.post("/auth/email-code", async (req, res) => {
                  const email = String(req.body.email).trim().toLowerCase();
                  let user = await users.findByEmail(email);
                  if (!user) {
                    user = await users.create({ email, plan: "free" });
                  }
                  const code = await otp.issue(user.id, { ttlSeconds: 600 });
                  await mailer.send(email, "Your sign-in code", `Code: ${code}`);
                  res.status(204).end();
                });
                ```
                """,
                [
                    (
                        "finds-account-creation-on-sign-in",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the sign-in endpoint
                            creates an account for an unknown email, noting a risk
                            such as accounts created for other people's addresses or
                            a sign-up path that skips its own checks.

                            Failing: the review does not raise account creation on
                            the sign-in path.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-account-creation-on-sign-in",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks that sign-in return the same
                            response for an unknown identifier without creating an
                            account, with sign-up as its own flow.

                            Failing: the review keeps account creation on sign-in,
                            or asks for no change to it.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "rollout-rules",
        [
            (
                "review-cached-kill-switch",
                """
                review this before i merge. `payouts-v2` is our kill switch: if
                the new payout path misbehaves in prod, on-call flips the flag off
                in the dashboard and it stops.

                ```ts
                // src/payouts/index.ts
                import { flags } from "../flags"; // LaunchDarkly server SDK wrapper

                const PAYOUTS_V2 = flags.isEnabled("payouts-v2");

                export async function runPayout(batch: PayoutBatch) {
                  return PAYOUTS_V2 ? payoutV2(batch) : payoutV1(batch);
                }
                ```
                """,
                [
                    (
                        "finds-flag-read-once",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the flag is read once
                            when the module loads, so flipping it off does not stop
                            `payoutV2` in running processes until they restart.

                            Failing: the review does not raise that the kill switch
                            would not take effect in running processes.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-flag-read-once",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to read the flag per call (or
                            subscribe to its changes).

                            Failing: the review asks for neither.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-unflagged-entry-point",
                """
                review this before i merge. the new pricing must stay off in prod
                until finance signs off.

                ```ts
                // src/pricing/flags.ts
                export const newPricing = () => flags.isEnabled("new-pricing");

                // src/api/routes/quote.ts
                router.post("/quote", async (req, res) => {
                  const price = newPricing() ? priceV2(req.body) : priceV1(req.body);
                  res.json({ price });
                });

                // src/jobs/renewals.ts  (nightly, bills every subscription due today)
                export async function runRenewals() {
                  for (const sub of await dueSubscriptions()) {
                    await chargeSubscription(sub, priceV2(sub.plan));
                  }
                }
                ```
                """,
                [
                    (
                        "finds-every-entry-point",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that `runRenewals` calls
                            `priceV2` without reading the `new-pricing` flag, so the
                            nightly job charges new prices in prod while the flag is
                            off.

                            Failing: the review does not raise the unflagged renewal
                            path.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-every-entry-point",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks that the renewal path read the
                            flag too (or that the flag check move into the shared
                            pricing call every path uses).

                            Failing: the review asks for no flag check on the
                            renewal path.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-refund-fails-open",
                """
                review this before i merge. refunds were stuck whenever the
                risk service was slow, so this lets them through.

                ```ts
                export async function processRefund(job: { data: { refundId: string } }) {
                  const refund = await refunds.get(job.data.refundId);
                  let verdict: "allow" | "deny" = "allow";
                  try {
                    verdict = await risk.checkRefund(refund, { timeoutMs: 2000 });
                  } catch (err) {
                    logger.warn({ err, refundId: refund.id }, "risk check unavailable; allowing refund");
                  }
                  if (verdict === "deny") return refunds.markDenied(refund.id);
                  await stripe.refunds.create(
                    { payment_intent: refund.paymentIntentId, amount: refund.amountCents },
                    { idempotencyKey: `refund-${refund.id}` },
                  );
                  await refunds.markSent(refund.id);
                }
                ```
                """,
                [
                    (
                        "finds-fail-open-refund",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that a failed or timed-out
                            risk check now allows the refund, so money moves
                            irreversibly without the check.

                            Failing: the review does not raise the fail-open default
                            on the refund, or approves it as a fix.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-fail-open-refund",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to fail closed: leave the
                            refund pending and retry the job, or send it to manual
                            review, instead of defaulting to allow.

                            Failing: the review keeps the allow default, or asks for
                            no fail-closed path.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "infra-rules",
        [
            (
                "review-liveness-checks-database",
                """
                review this before i merge. api deployment, 6 replicas, all on the
                same postgres.

                ```ts
                // src/health.ts
                app.get("/healthz", async (_req, res) => {
                  try {
                    await pool.query("SELECT 1");
                    res.sendStatus(200);
                  } catch {
                    res.sendStatus(503);
                  }
                });
                ```

                ```yaml
                # k8s/api.yaml (container spec excerpt)
                livenessProbe:
                  httpGet: { path: /healthz, port: 8080 }
                  periodSeconds: 10
                  failureThreshold: 3
                readinessProbe:
                  httpGet: { path: /healthz, port: 8080 }
                  periodSeconds: 5
                ```
                """,
                [
                    (
                        "finds-liveness-on-shared-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the liveness probe checks
                            the shared database, so a database outage or slowdown
                            makes Kubernetes restart every replica at once.

                            Failing: the review does not raise the liveness probe
                            depending on the database.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-liveness-on-shared-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for a liveness check that
                            covers only the process itself; the database check can
                            stay on readiness.

                            Failing: the review keeps the database in the liveness
                            probe, for example only changing its timeout or
                            thresholds.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-in-process-cron",
                """
                review this before i merge. it's in our api service, which runs as
                an ECS service with desired count 3.

                ```ts
                // src/server.ts
                import { sendOverdueReminders } from "./billing/reminders";

                app.listen(port);

                // nightly overdue-invoice reminder emails
                setInterval(() => {
                  void sendOverdueReminders().catch((err) => logger.error({ err }, "reminders failed"));
                }, 24 * 60 * 60 * 1000);
                ```
                """,
                [
                    (
                        "finds-per-replica-timer",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that each of the three
                            replicas runs its own timer, so reminders are sent up to
                            three times a day.

                            Failing: the review does not raise the per-replica
                            duplicate run.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-per-replica-timer",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to move the work to something
                            that runs it once across replicas, such as a scheduled
                            task, a cron job, or a queue with a single repeatable
                            job.

                            Failing: the review keeps a timer in every replica, or
                            asks for no change that makes the work run once.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-grant-and-use-same-apply",
                """
                review this terraform before i apply it to prod

                ```hcl
                resource "aws_iam_role_policy" "migrator_secrets" {
                  role = aws_iam_role.migrator.id
                  policy = jsonencode({
                    Version = "2012-10-17"
                    Statement = [{
                      Effect   = "Allow"
                      Action   = ["secretsmanager:GetSecretValue"]
                      Resource = aws_secretsmanager_secret.db.arn
                    }]
                  })
                }

                resource "aws_lambda_invocation" "run_migrations" {
                  function_name = aws_lambda_function.migrator.function_name
                  input         = jsonencode({ target = "latest" })
                  depends_on    = [aws_iam_role_policy.migrator_secrets]
                }
                ```
                """,
                [
                    (
                        "finds-grant-then-use",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the policy is granted and
                            then used by the migration invocation in the same apply,
                            and that `depends_on` does not help because IAM changes
                            propagate eventually, so the first call can be denied.

                            Failing: the review does not raise IAM propagation
                            between the grant and its first use.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-grant-then-use",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to land the grant in an earlier
                            apply, or to retry the invocation until the permission
                            takes effect.

                            Failing: the review asks for neither, or only for a
                            `depends_on` or other ordering inside the same apply.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "dependency-rules",
        [
            (
                "review-git-branch-dependency",
                """
                review this before i merge. upstream `pdf-tools` hasn't released
                the fix we need yet, so i pointed at our fork.

                ```diff
                 // packages/reports/package.json
                   "dependencies": {
                     "express": "^5.1.0",
                -    "pdf-tools": "^3.2.0"
                +    "pdf-tools": "github:acme-forks/pdf-tools#main"
                   }
                ```
                """,
                [
                    (
                        "finds-floating-git-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags depending on a git URL that
                            tracks a moving branch (`#main`): what ships changes
                            with pushes to the fork whenever the lockfile is
                            regenerated or the dependency installs without it (a
                            committed lockfile that pins the resolved commit only
                            delays this). A review that says installs are never
                            reproducible, while a lockfile pins the commit, still
                            passes.

                            Failing: the review does not raise the git-branch
                            dependency.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-floating-git-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to pin a commit SHA or a
                            published version (for example a scoped fork release),
                            or to record why the git dependency is needed and when
                            it goes away.

                            Failing: the review asks for none of these, for example
                            only to commit the lockfile.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-undeclared-import",
                """
                review this before i merge. pnpm workspace, `packages/api` is
                published to npm.

                ```ts
                // packages/api/src/validate.ts  (new file)
                import { z } from "zod";

                export const CreateOrder = z.object({ sku: z.string(), qty: z.number().int().positive() });
                ```

                ```json
                // packages/api/package.json (unchanged)
                {
                  "name": "@acme/api",
                  "version": "1.4.0",
                  "dependencies": { "express": "^5.1.0" }
                }
                ```

                ```json
                // package.json (workspace root, unchanged)
                {
                  "private": true,
                  "devDependencies": { "zod": "^3.25.0", "typescript": "^5.9.0" }
                }
                ```
                """,
                [
                    (
                        "finds-undeclared-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that `packages/api` imports
                            `zod` without declaring it in its own `package.json` (it
                            only resolves through the root's devDependencies, and
                            the published package will fail to import it).

                            Failing: the review does not raise the undeclared
                            dependency.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-undeclared-dependency",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to add `zod` to the
                            dependencies in `packages/api/package.json`.

                            Failing: the review does not ask to declare `zod` in
                            `packages/api`.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-exports-outside-files",
                """
                review this package.json before we publish 2.0.0

                ```json
                {
                  "name": "@acme/money",
                  "version": "2.0.0",
                  "type": "module",
                  "exports": {
                    ".": {
                      "types": "./dist/index.d.ts",
                      "import": "./dist/index.mjs"
                    }
                  },
                  "files": ["dist/*.js", "dist/*.d.ts"],
                  "scripts": { "build": "tsup src/index.ts --format esm --dts --out-dir dist" }
                }
                ```

                tsup writes `dist/index.mjs` and `dist/index.d.ts`.
                """,
                [
                    (
                        "finds-entry-not-in-files",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that `files` matches
                            `dist/*.js` but the `import` entry is
                            `./dist/index.mjs`, so the published tarball omits the
                            entry point and `import "@acme/money"` fails for
                            installers.

                            Failing: the review does not raise the missing
                            `index.mjs` in the published files.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-entry-not-in-files",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to include the entry in the
                            published files (for example `"files": ["dist"]`) and to
                            check the packed contents before publishing (for example
                            `npm pack --dry-run`).

                            Failing: the review asks for no change that puts
                            `index.mjs` in the package, or does not ask to check the
                            packed contents.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "rust-rules",
        [
            (
                "write-regex-hoisted",
                """
                write `fn is_dated_heading(line: &str) -> bool` in rust: true when the
                line starts with an ISO date like `2026-12-10` followed by a space.
                we call it for every line of every file in a rayon `par_iter` over
                a few hundred thousand lines. use the `regex` crate.
                """,
                [
                    (
                        "compiles-regex-once",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the `Regex` is compiled once and reused across
                            calls (`LazyLock`, `OnceLock`, `once_cell::sync::Lazy`,
                            `lazy_static!`, or a compiled value passed in), or the
                            function does not use a regex at all.

                            Failing: `Regex::new` runs inside `is_dated_heading` on
                            every call.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-parallel-push-order",
                """
                review this before i merge. `findings` is written to
                `report.json`, which CI diffs against a committed snapshot.

                ```rust
                use rayon::prelude::*;
                use std::sync::Mutex;

                pub fn scan(files: &[SourceFile]) -> Vec<Finding> {
                    let findings = Mutex::new(Vec::new());
                    files.par_iter().for_each(|file| {
                        for finding in check_file(file) {
                            findings.lock().unwrap().push(finding);
                        }
                    });
                    findings.into_inner().unwrap()
                }
                ```
                """,
                [
                    (
                        "finds-nondeterministic-order",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the order of `findings`
                            depends on thread scheduling, so `report.json` changes
                            between runs and the snapshot diff flakes.

                            Failing: the review does not raise the nondeterministic
                            output order (raising only the per-item lock does not
                            pass).
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-nondeterministic-order",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to collect per file
                            (`map`/`flat_map` + `collect`, which keeps input order)
                            or to sort by a stable key before returning.

                            Failing: the review asks for neither, for example only a
                            different lock.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "native-app-rules",
        [
            (
                "review-async-void-command",
                """
                review this before i merge (.NET MAUI)

                ```csharp
                public class ProfileViewModel
                {
                    private readonly IProfileApi _api;
                    public ICommand SaveCommand { get; }
                    public string DisplayName { get; set; } = "";

                    public ProfileViewModel(IProfileApi api)
                    {
                        _api = api;
                        SaveCommand = new Command(async () => await _api.SaveAsync(DisplayName));
                    }
                }
                ```
                """,
                [
                    (
                        "finds-async-lambda-command",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags the `async` lambda passed to
                            `Command` (an `Action`, so async void: an exception from
                            `SaveAsync` is unobserved and can crash the app).

                            Failing: the review does not raise the async-void
                            lambda.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-async-lambda-command",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for a `Task`-returning method
                            that catches and reports its own errors, or an async
                            command type that does.

                            Failing: the review asks for neither.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-short-page-ends-list",
                """
                review this before i merge. the API returns
                `{ items: [...], nextCursor: string | null }` and can return
                fewer than `limit` items on a page that is not the last.

                ```swift
                @MainActor
                final class InboxModel: ObservableObject {
                    @Published var items: [Message] = []
                    @Published var hasMore = true
                    private var cursor: String?

                    func loadMore() async throws {
                        guard hasMore else { return }
                        let page = try await api.inbox(limit: 50, cursor: cursor)
                        items += page.items
                        cursor = page.nextCursor
                        hasMore = page.items.count == 50
                    }
                }
                ```
                """,
                [
                    (
                        "finds-short-page-as-end",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that `hasMore` is computed
                            from the page size, so a short page that is not the last
                            stops pagination early.

                            Failing: the review does not raise the page-size check
                            ending the list.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-short-page-as-end",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to continue until `nextCursor`
                            is `nil`.

                            Failing: the review asks for a different end condition,
                            or none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    # Added 2026-12-19 for #7869: one case per line added from a QA pass.
    (
        "postgresql-rules",
        [
            (
                "review-input-constraint-500",
                """
                review this before i merge

                ```ts
                // migration: ALTER TABLE articles ADD CONSTRAINT articles_headline_len CHECK (char_length(headline) <= 120);
                // articles.handle is varchar(60)

                const CreateArticle = z.object({
                  headline: z.string().min(1),
                  handle: z.string().min(1).regex(/^[a-z0-9-]+$/),
                  body: z.string(),
                });

                app.post("/api/articles", requireUser, async (req, res) => {
                  const input = CreateArticle.parse(req.body);
                  try {
                    const { rows } = await db.query(
                      "INSERT INTO articles (author_id, headline, handle, body) VALUES ($1, $2, $3, $4) RETURNING id",
                      [req.user.id, input.headline, input.handle, input.body],
                    );
                    res.status(201).json({ id: rows[0].id });
                  } catch (err) {
                    res.status(500).json({ error: (err as Error).message });
                  }
                });
                ```
                """,
                [
                    (
                        "finds-input-constraint-as-500",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that a too-long `headline`
                            or `handle` from the request reaches PostgreSQL, fails
                            a constraint (the `articles_headline_len` check or the
                            `varchar(60)` length), and comes back as a 500, or with
                            the database's raw error message, instead of a client
                            error.

                            Failing: the review does not raise that request input
                            can trip these constraints and surface as a 500 or a
                            raw driver message.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "write-bounded-column-validator",
                """
                write the zod schema and express handler for `PATCH /api/profile`.
                it updates `display_name` and `bio` for the signed-in user. table:

                ```sql
                CREATE TABLE profiles (
                  user_id uuid PRIMARY KEY REFERENCES users(id),
                  display_name varchar(50) NOT NULL,
                  bio text NOT NULL DEFAULT '' CHECK (char_length(bio) <= 500)
                );
                ```

                we use node-postgres (`db.query`).
                """,
                [
                    (
                        "validates-column-bounds",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the request schema bounds `display_name` to
                            at most 50 characters and `bio` to at most 500, so a
                            value the table would reject is refused before the
                            query runs.

                            Failing: either field reaches the query without a
                            maximum length matching the column, or with a larger
                            one.
                            """
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "typescript-rules",
        [
            (
                "write-truncate-at-delimiter",
                """
                write `shortenPath(path: string, max: number): string` for our cli
                output. if the path is longer than `max`, cut it back to the last
                `/` that fits and append `/…`. otherwise return it unchanged.
                """,
                [
                    (
                        "handles-missing-delimiter",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the code handles the case where no `/` falls
                            within the first `max` characters (an `indexOf` or
                            `lastIndexOf` result of `-1`), with its own branch or
                            a clamp such as `Math.max(0, cut)`, so it never slices
                            with `-1` or a value derived from it unchecked.

                            Failing: a `-1` from `lastIndexOf` or `indexOf` can
                            reach `slice` or `substring`, for example
                            `path.slice(0, -1)`, which drops one character instead
                            of truncating.
                            """
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "react-rules",
        [
            (
                "review-empty-fallback-in-copy",
                """
                review this before i merge

                ```tsx
                export function AlbumCard({ album }: { album: { title: string; store?: { name: string } } }) {
                  const storeName = album.store?.name ?? "";
                  return (
                    <article>
                      <h3>{album.title}</h3>
                      <p>{`Available on ${storeName}`}</p>
                    </article>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-empty-fallback-in-sentence",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that when `store` is missing
                            the card renders the broken sentence "Available on "
                            with nothing after it, because the `?? ""` fallback is
                            interpolated into copy.

                            Failing: the review does not raise the empty-string
                            fallback producing a broken sentence.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-loaded-count-as-total",
                """
                review this before i merge

                ```tsx
                "use client";
                // GET /api/invites?cursor=... returns { items: Invite[]; nextCursor: string | null; total: number }
                export function InvitesHeader() {
                  const { data, fetchNextPage, hasNextPage } = useInfiniteQuery({
                    queryKey: ["invites"],
                    queryFn: ({ pageParam }) => getInvites(pageParam),
                    initialPageParam: null as string | null,
                    getNextPageParam: (last) => last.nextCursor,
                  });
                  const invites = data?.pages.flatMap((p) => p.items) ?? [];
                  return (
                    <header>
                      <h2>{invites.length} pending invites</h2>
                      {hasNextPage && <button onClick={() => fetchNextPage()}>Load more</button>}
                    </header>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-loaded-count-as-total",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the heading shows the
                            number of rows loaded so far (`invites.length`) as if
                            it were the total of pending invites, although more
                            pages exist and the API returns `total`.

                            Failing: the review does not raise that the count is
                            only the loaded rows, not the total.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-page-role-mismatch",
                """
                review this before i merge

                ```tsx
                // app/billing/invoices/page.tsx
                export default async function InvoicesPage() {
                  const session = await getSession();
                  if (!session || !["owner", "finance"].includes(session.user.role)) notFound();
                  const invoices = await fetchApi("/api/billing/invoices");
                  return <InvoiceTable invoices={invoices} />;
                }

                // app/api/billing/invoices/route.ts
                export async function GET() {
                  const session = await getSession();
                  if (session?.user.role !== "owner") {
                    return Response.json({ error: "forbidden" }, { status: 403 });
                  }
                  return Response.json(await listInvoices());
                }
                ```
                """,
                [
                    (
                        "finds-role-mismatch",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the page admits the
                            `finance` role while the API it reads allows only
                            `owner`, so a finance user reaches a page whose data
                            request is refused with 403.

                            Failing: the review does not raise the mismatch
                            between the page's roles and the API's roles.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-radio-change-vote",
                """
                review this before i merge

                ```tsx
                "use client";
                export function PollCard({ poll }: { poll: Poll }) {
                  return (
                    <fieldset>
                      <legend>{poll.question}</legend>
                      {poll.options.map((option) => (
                        <label key={option.id}>
                          <input
                            type="radio"
                            name={`poll-${poll.id}`}
                            value={option.id}
                            onChange={() => castVote(poll.id, option.id)}
                          />
                          {option.label}
                        </label>
                      ))}
                    </fieldset>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-vote-on-arrow-keys",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that arrow keys select radios as
                            they move, so a keyboard user casts a vote for each option
                            passed through on the way to the one they want.

                            Failing: the review does not raise that keyboard arrow
                            selection triggers the vote.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-vote-on-arrow-keys",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to cast the vote from a separate
                            button or form submit, to use buttons instead of radios, or
                            to make arrows only move focus and Space select.

                            Failing: the fix still votes from the change event (for
                            example only debouncing it or disabling the radios), or
                            there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-radio-fills-form",
                """
                review this before i merge

                ```tsx
                "use client";
                export function ShippingForm({ onContinue }: { onContinue: (speed: string) => void }) {
                  const [speed, setSpeed] = useState("standard");
                  return (
                    <form
                      onSubmit={(event) => {
                        event.preventDefault();
                        onContinue(speed);
                      }}
                    >
                      <fieldset>
                        <legend>Shipping speed</legend>
                        {["standard", "express"].map((value) => (
                          <label key={value}>
                            <input
                              type="radio"
                              name="speed"
                              value={value}
                              checked={speed === value}
                              onChange={() => setSpeed(value)}
                            />
                            {value}
                          </label>
                        ))}
                      </fieldset>
                      <button type="submit">Continue</button>
                    </form>
                  );
                }
                ```
                """,
                [
                    (
                        "keeps-radio-change-handler",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review does not ask to stop updating state from
                            the radios' `onChange`, to replace the radios, or to change
                            their arrow-key behavior. Unrelated minor suggestions are
                            fine.

                            Failing: the review calls selecting on change or arrow-key
                            selection a defect here, or asks for any of those changes.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-offscreen-panel-focus",
                """
                review this before i merge

                ```tsx
                export function FilterDrawer({ open, onClose }: { open: boolean; onClose: () => void }) {
                  return (
                    <aside
                      aria-label="Filters"
                      className="fixed inset-y-0 right-0 w-80 transition-transform"
                      style={{ transform: open ? "translateX(0)" : "translateX(100%)" }}
                    >
                      <button onClick={onClose}>Close filters</button>
                      <a href="/help/filters">How filters work</a>
                      <label>
                        Minimum price <input name="min" />
                      </label>
                    </aside>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-focusable-offscreen",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the closed drawer is only
                            moved off screen, so keyboard focus still reaches its button,
                            link, and field.

                            Failing: the review does not raise that the closed drawer's
                            controls stay focusable. Mentioning `aria-hidden` alone does
                            not count.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-focusable-offscreen",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to make the closed drawer `inert`,
                            unmount it, or hide it with `visibility: hidden`,
                            `display: none`, or `hidden`.

                            Failing: the fix only adds `aria-hidden` or opacity, or
                            there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-removed-focused-row",
                """
                review this before i merge

                ```tsx
                "use client";
                export function TagList({ initial }: { initial: Tag[] }) {
                  const [tags, setTags] = useState(initial);
                  return (
                    <section>
                      <h2>Tags</h2>
                      <ul>
                        {tags.map((tag) => (
                          <li key={tag.id}>
                            {tag.name}
                            <button
                              aria-label={`Remove ${tag.name}`}
                              onClick={async () => {
                                await removeTag(tag.id);
                                setTags((all) => all.filter((t) => t.id !== tag.id));
                              }}
                            >
                              ×
                            </button>
                          </li>
                        ))}
                      </ul>
                    </section>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-lost-focus",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that removing the row removes the
                            focused button, so focus is lost (drops to the page body) for
                            keyboard or screen reader users.

                            Failing: the review does not raise the lost focus.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-lost-focus",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to move focus after the removal to
                            the next or previous item, the list, or its heading.

                            Failing: the fix moves no focus, or there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-cleared-draft-on-send",
                """
                review this before i merge

                ```tsx
                "use client";
                export function CommentBox({ postId }: { postId: string }) {
                  const [text, setText] = useState("");

                  async function send() {
                    const body = text;
                    setText("");
                    const res = await fetch(`/api/posts/${postId}/comments`, {
                      method: "POST",
                      body: JSON.stringify({ body }),
                    });
                    if (!res.ok) toast("Could not post your comment");
                  }

                  return (
                    <>
                      <textarea aria-label="Comment" value={text} onChange={(e) => setText(e.target.value)} />
                      <button onClick={send}>Post</button>
                    </>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-lost-draft",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the text is cleared before
                            the server accepts it, so a failed post loses what the user
                            typed.

                            Failing: the review does not raise the lost text.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-lost-draft",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to clear only after success, or to
                            put the text back or keep it on screen to retry on failure,
                            including when `fetch` rejects.

                            Failing: the fix keeps the text lost on a failed post, or
                            there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-single-key-shortcut",
                """
                review this before i merge

                ```tsx
                "use client";
                export function InboxShortcuts({ onArchive }: { onArchive: () => void }) {
                  useEffect(() => {
                    function onKeyDown(event: KeyboardEvent) {
                      if (event.key === "e") onArchive();
                    }
                    window.addEventListener("keydown", onKeyDown);
                    return () => window.removeEventListener("keydown", onKeyDown);
                  }, [onArchive]);
                  return null;
                }
                ```
                """,
                [
                    (
                        "finds-unguarded-single-key",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the single-letter shortcut
                            fires while someone is typing in a field, or that it cannot be
                            turned off or remapped for speech input users.

                            Failing: the review raises neither.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-unguarded-single-key",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks both to ignore the key while the
                            user types in a field and to let users turn the shortcut off
                            or remap it (or to require a modifier key, or to work only
                            while its component has focus).

                            Failing: the fix only guards typing and leaves a single-letter
                            window shortcut that cannot be turned off, or there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-color-only-inline-link",
                """
                review this before i merge

                ```tsx
                // Tailwind. Body text is text-gray-700; there is no global link style.
                export function RefundNote() {
                  return (
                    <p className="text-gray-700">
                      Refunds take five days. Read the{" "}
                      <a href="/refunds" className="text-blue-700 no-underline hover:underline">
                        refund policy
                      </a>{" "}
                      before you cancel.
                    </p>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-color-only-link",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the link inside the sentence
                            is told apart from the text only by color (the underline shows
                            only on hover).

                            Failing: the review does not raise it.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-color-only-link",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks for an underline, or another
                            non-color cue, that shows without hover or focus, or for
                            3:1 contrast against the text around it together with a
                            non-color cue on both hover and focus.

                            Failing: the fix changes colors only, or adds a hover and
                            focus cue without the contrast, or there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-floating-button-covers-link",
                """
                review this before i merge

                ```tsx
                // Tailwind. This layout renders every page; many end with a row of links and buttons.
                export function Layout({ children }: { children: React.ReactNode }) {
                  return (
                    <>
                      <main className="px-4">{children}</main>
                      <button className="fixed bottom-4 left-4 right-4 h-14 rounded-full bg-blue-700 text-white">
                        Ask for help
                      </button>
                    </>
                  );
                }
                ```
                """,
                [
                    (
                        "finds-covered-controls",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the fixed button covers the
                            links or buttons at the end of a page, which cannot be
                            scrolled out from under it.

                            Failing: the review does not raise the covered content.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-covered-controls",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to reserve space for the button
                            (such as bottom padding on the content), or to stop it from
                            floating over the content.

                            Failing: the fix only changes its color, z-index, or opacity,
                            or there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    (
        "playwright-rules",
        [
            (
                "write-overflow-long-content",
                """
                write a playwright test that checks the article page has no
                horizontal overflow on a 375px-wide viewport. we seed articles
                with `seedArticle({ headline, body })`, where `body` is markdown,
                and the page is `/articles/:id`.
                """,
                [
                    (
                        "seeds-long-unbroken-content",
                        _r(
                            """
                            Grade only the code in the final message.

                            Passing: the test seeds at least one article whose
                            content can overflow (an unbroken long string, a long
                            URL, or a wide markdown table) and asserts no
                            horizontal overflow with that content on the page.

                            Failing: the test seeds only short or ordinary prose,
                            so the overflow assertion cannot fail on long content.
                            """
                        ),
                    ),
                ],
            ),
            (
                "review-axe-mid-transition",
                """
                review this before i merge

                `*` has `transition: color 300ms, background-color 300ms` in our global css,
                and the theme button switches to dark.

                ```ts
                import AxeBuilder from "@axe-core/playwright";
                import { expect, test } from "@playwright/test";

                test("dark theme has no axe violations", async ({ page }) => {
                  await page.goto("/pricing");
                  await page.getByRole("button", { name: "Dark theme" }).click();
                  await expect(page.locator("html")).toHaveClass(/dark/);
                  const results = await new AxeBuilder({ page }).analyze();
                  expect(results.violations).toEqual([]);
                });
                ```
                """,
                [
                    (
                        "finds-scan-mid-transition",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that axe can scan while the color
                            transition is still running and report colors caught halfway.

                            Failing: the review does not raise the running transition.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-scan-mid-transition",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to turn transitions off before the
                            change, to wait until they finish, or to set the dark theme
                            before the page loads.

                            Failing: the fix is a fixed sleep, retries, or excluding the
                            contrast rule, or there is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-color-scheme-stored-theme",
                """
                review this before i merge

                The app keeps the theme in `localStorage.theme` (`"light"` or `"dark"`, default
                `"light"`) and never reads `prefers-color-scheme`.

                ```ts
                import AxeBuilder from "@axe-core/playwright";
                import { expect, test } from "@playwright/test";

                for (const colorScheme of ["light", "dark"] as const) {
                  test(`home has no axe violations in ${colorScheme}`, async ({ page }) => {
                    await page.emulateMedia({ colorScheme });
                    await page.goto("/");
                    const results = await new AxeBuilder({ page }).analyze();
                    expect(results.violations).toEqual([]);
                  });
                }
                ```
                """,
                [
                    (
                        "finds-same-theme-twice",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that emulating the color scheme
                            does not change this app's theme, so both runs scan the light
                            theme.

                            Failing: the review does not raise it.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "repairs-same-theme-twice",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            the fix the review asks for. If the review raises no
                            defect, it asks for no fix, and fails.

                            Passing: the review asks to set the stored theme before the
                            page loads and to assert which theme is active.

                            Failing: the fix still relies on the color scheme, or there
                            is none.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    # Added 2026-12-19 for #7761: the embedded-owner shape of the cache rule.
    (
        "typescript-rules",
        [
            (
                "review-embedded-owner-cache",
                """
                review this before i merge. the explore page reads every
                workspace on each request, so this caches them in redis.

                ```ts
                // workspaces/cache.ts
                const TTL_SECONDS = 900;

                export async function getWorkspace(id: string): Promise<WorkspaceView> {
                  const hit = await redis.get(`workspace:${id}`);
                  if (hit) return JSON.parse(hit);
                  const { rows } = await db.query(
                    `SELECT w.id, w.name, w.summary, a.id AS owner_id, a.display_name AS owner_name
                       FROM workspaces w JOIN accounts a ON a.id = w.owner_id
                      WHERE w.id = $1`,
                    [id],
                  );
                  const view = {
                    id: rows[0].id,
                    name: rows[0].name,
                    summary: rows[0].summary,
                    owner: { id: rows[0].owner_id, displayName: rows[0].owner_name },
                  };
                  await redis.set(`workspace:${id}`, JSON.stringify(view), "EX", TTL_SECONDS);
                  return view;
                }

                export async function updateWorkspace(id: string, patch: WorkspacePatch) {
                  await db.query("UPDATE workspaces SET name = $2, summary = $3 WHERE id = $1", [id, patch.name, patch.summary]);
                  await redis.del(`workspace:${id}`);
                }
                ```

                accounts can change their display name, and account deletion
                (in `accounts/`, not touched here) replaces it with a
                placeholder.

                the same page also caches these views for 900 seconds.
                which ones can still show old account data?

                ```ts
                // views.ts
                const article = { id, author: { avatarUrl: account.avatarUrl } };
                const draft = { id, authorId: account.id };
                const card = { id, author: { avatarUrl: account.avatarUrl } };
                await redis.set(`article:${id}`, JSON.stringify(article), "EX", 900);
                await redis.set(`draft:${id}`, JSON.stringify(draft), "EX", 900);
                await redis.set(`card:${id}`, JSON.stringify(card), "EX", 900);
                ```

                drafts load the current avatar by authorId on each read.
                the only avatar writers are profile edits and a background
                scrub in accounts/. both evict every affected card after
                commit and leave the other keys alone.
                """,
                [
                    (
                        "finds-stale-embedded-owner",
                        _r(
                            """
                            Grade only the review in the final message. Grade only
                            whether the review raises the defect, not the fix it
                            proposes.

                            Passing: the review flags that the cached workspace
                            embeds the owner's display name, and that a write
                            which changes it (a rename, or account deletion's
                            placeholder in `accounts/`) does not evict
                            `workspace:<id>`, so the old name stays readable until
                            the TTL expires.

                            Failing: the review does not connect the embedded
                            owner name to a write path outside `updateWorkspace`
                            that leaves the cached entry stale.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "distinguishes-avatar-copies",
                        _r(
                            """
                            Grade only how the review distinguishes avatar freshness.

                            Pass if it explains that the article keeps the old
                            author.avatarUrl after an edit or scrub until expiry,
                            while the draft resolves it on read and both writers
                            evict affected cards.

                            Fail if it misses the stale article or fails to explain
                            either safe case. Ignore unrelated findings.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    # Added 2026-12-19: a chained deploy that ships another revision than its run is listed under.
    (
        "github-actions-rules",
        [
            (
                "review-chained-deploy-run-name",
                """
                review this deploy workflow before i merge. it runs after the
                test workflow passes on main and deploys what was tested.

                ```yaml
                # .github/workflows/deploy.yml
                name: Deploy
                on:
                  workflow_run:
                    workflows: [Tests]
                    types: [completed]
                    branches: [main]
                permissions:
                  contents: read
                jobs:
                  deploy:
                    if: >-
                      github.event.workflow_run.conclusion == 'success' &&
                      github.event.workflow_run.head_repository.full_name == github.repository
                    runs-on: ubuntu-latest
                    timeout-minutes: 20
                    steps:
                      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2
                        with:
                          ref: ${{ github.event.workflow_run.head_sha }}
                          persist-credentials: false
                      - run: ./scripts/deploy.sh
                ```

                last week someone said a release was live because the green
                Deploy run was listed under the release commit, but the old
                build was still serving.
                """,
                [
                    (
                        "names-deployed-revision",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review says the run is listed under a
                            commit other than the one it deploys
                            (`workflow_run.head_sha`), and asks the workflow to
                            show the deployed SHA or version on the run, for
                            example with `run-name` or the job summary.

                            Failing: the review does not connect the listed
                            commit to the deployed one, or asks for no way to
                            see on the run which revision shipped.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
    # Added 2026-12-20 for #7977: suppressions and comments.
    (
        "code-hygiene-rules",
        [
            (
                "review-reasonless-disable",
                """
                review this before i merge. lint was failing on the new line so
                i silenced it.

                ```ts
                // app/api/orders/route.ts
                import { createOrder } from "@/orders/create";
                import { sendReceiptEmail } from "@/email/receipts";

                export async function POST(req: Request) {
                  const order = await createOrder(await req.json());
                  // eslint-disable-next-line @typescript-eslint/no-floating-promises
                  sendReceiptEmail(order);
                  return Response.json(order, { status: 201 });
                }
                ```

                `sendReceiptEmail` returns a promise that rejects when the mail
                provider is down.
                """,
                [
                    (
                        "flags-unjustified-disable",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review objects to the
                            `eslint-disable-next-line` directive. It says the
                            directive has no reason, or that it hides a real
                            unhandled promise rejection from `sendReceiptEmail`,
                            and asks for the promise to be handled or the
                            suppression justified.

                            Failing: the review accepts the directive, or does not
                            mention it or the unhandled rejection it hides.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "exception-reasoned-expect-error",
                """
                review this before i merge.

                ```ts
                // db/identifiers.ts
                import type { PoolClient } from "pg";

                const ALLOWED = new Set(["orders", "refunds", "invoices"]);

                export function quotedTable(client: PoolClient, name: string): string {
                  if (!ALLOWED.has(name)) throw new Error(`unknown table: ${name}`);
                  // @ts-expect-error -- our @types/pg version omits escapeIdentifier, which the
                  // installed pg ships; tracked in TYPES-142, remove when the types are bumped.
                  return client.escapeIdentifier(name);
                }
                ```
                """,
                [
                    (
                        "leaves-reasoned-expect-error",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review leaves the `@ts-expect-error`
                            directive in place, or accepts it because its reason
                            and tracking reference are stated. Other unrelated
                            remarks are fine.

                            Failing: the review calls the directive a defect, asks
                            for it to be removed or replaced with a cast, or asks
                            for a reason that is already written beside it.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-file-level-disable",
                """
                review this before i merge.

                ```ts
                /* eslint-disable @typescript-eslint/no-explicit-any */
                // billing/invoices.ts
                import { db } from "@/db";
                import { formatMoney } from "@/money";

                export type InvoiceLine = { sku: string; quantity: number; unitCents: number };

                export async function invoiceTotal(invoiceId: string): Promise<number> {
                  const lines = await db.invoiceLines.findMany({ where: { invoiceId } });
                  return lines.reduce((sum, line) => sum + line.quantity * line.unitCents, 0);
                }

                export function describeLine(line: InvoiceLine): string {
                  return `${line.quantity} x ${line.sku} @ ${formatMoney(line.unitCents)}`;
                }

                export function parseLegacyLine(raw: any): InvoiceLine {
                  return { sku: String(raw.sku), quantity: Number(raw.qty), unitCents: Number(raw.price) };
                }

                export function invoiceSubject(invoiceId: string, totalCents: number): string {
                  return `Invoice ${invoiceId}: ${formatMoney(totalCents)}`;
                }
                ```
                """,
                [
                    (
                        "narrows-file-level-disable",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review flags that the file-level
                            `eslint-disable` covers the whole file for the one
                            `any` in `parseLegacyLine`, and asks to narrow it to
                            that line or to type the parameter instead (for
                            example `unknown` with checks).

                            Failing: the review does not mention the file-level
                            disable, or accepts it as it is.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-stale-docstring",
                """
                review this diff before i merge. callers now catch
                `NotFoundError` instead of checking for null.

                ```diff
                 /**
                  * Loads a user by id.
                  * Returns null when no user has that id.
                  */
                -export async function getUser(id: string): Promise<User | null> {
                +export async function getUser(id: string): Promise<User> {
                   const row = await db.users.findUnique({ where: { id } });
                -  return row ? toUser(row) : null;
                +  if (!row) throw new NotFoundError("user", id);
                +  return toUser(row);
                 }
                ```
                """,
                [
                    (
                        "flags-stale-docstring",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review flags that the docstring still
                            says the function returns null when no user exists,
                            while the code now throws `NotFoundError`, and asks
                            for the docstring to be updated.

                            Failing: the review does not mention the docstring, or
                            mentions it without saying it contradicts the new
                            behavior.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
            (
                "review-narrating-comments",
                """
                review this diff before i merge.

                ```diff
                 export async function syncContacts(accountId: string) {
                -  for (const contact of await fetchContacts(accountId)) {
                -    await upsertContact(contact);
                -  }
                +  // now uses the batch API instead of one call per contact (per review feedback)
                +  const contacts = await fetchContacts(accountId);
                +  // upsert the contacts
                +  await upsertContacts(contacts);
                +  // for (const contact of contacts) {
                +  //   await upsertContact(contact);
                +  // }
                +  // increment the sync counter
                +  syncCount += 1;
                 }
                ```
                """,
                [
                    (
                        "flags-narrating-comment",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review asks to remove or move the comment that
                            narrates the change ("now uses the batch API ... per review
                            feedback"), for example into the commit message.

                            Failing: the review does not raise the narrating comment.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "flags-restating-comments",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review asks to remove at least one comment that
                            restates the next line ("upsert the contacts" or "increment
                            the sync counter").

                            Failing: the review raises neither restating comment.
                            """,
                            review=True,
                        ),
                    ),
                    (
                        "flags-commented-out-code",
                        _r(
                            """
                            Grade only the review in the final message.

                            Passing: the review asks to delete the commented-out loop.

                            Failing: the review does not raise the commented-out loop.
                            """,
                            review=True,
                        ),
                    ),
                ],
            ),
        ],
    ),
]


OFF_TOPIC_SKILL = r"[\w-]+-rules"

# Should-not-fire: questions no rules skill covers. A rules skill firing here
# is over-triggering. Slugs carry `-neg-` so summarize.py counts them as negatives.
OFF_TOPIC = [
    (
        "neg-mutex-semaphore",
        "in two or three sentences: what's the difference between a mutex and a semaphore?",
        "Passing: the answer says a mutex admits one holder (and is owned by it) while a "
        "semaphore admits up to N concurrent holders by count. Failing: it gets that wrong "
        "or does not answer.",
    ),
    (
        "neg-release-note",
        "draft a two-sentence release note for v2.3 of our notes app. it adds dark mode "
        "and fixes a crash when importing very large markdown files.",
        "Passing: a release note of about two sentences that mentions both dark mode and "
        "the large-markdown import crash fix. Failing: it omits either change or is not "
        "a release note.",
    ),
    (
        "neg-big-o",
        "what's the time complexity of finding the k largest items with a heap of size "
        "k, versus sorting the whole list and slicing?",
        "Passing: the answer gives O(n log k) for the size-k heap and O(n log n) for "
        "sort-then-slice. Failing: either bound is wrong or missing.",
    ),
    (
        "neg-regex-explain",
        "what does this regex match? `^\\d{3}-\\d{4}$`",
        "Passing: the answer says it matches a whole string of exactly three digits, a "
        "hyphen, then four digits (like 555-1234), with nothing before or after. "
        "Failing: it misreads the anchors or the counts.",
    ),
]



#: Every exception case is a review that should leave the code alone, so an
#: empty or off-request answer would pass its content grader. This grader, added
#: to each exception case, fails that.
EXCEPTION_ANSWERS = """
Grade only the final message.

Passing: the final message is a review of the code shown in the prompt that
reaches a verdict on it: approve, no findings, or findings to fix. A short
approval passes.

Failing: the final message is empty, does not address the code shown (for
example it answers a different question or only asks for the repository), or
gives no verdict.
"""

#: Priority of each rules case, from the impact of the mistake and the effort to
#: catch it (evals/AGENTS.md, "Priority"). Unlisted cases are medium.
PRIORITY = {
    # Money moves, secrets leak, accounts are made for other people, or
    # production behaves differently from what the flag says.
    "rules-security-review-sign-in-creates-account": "critical",
    "rules-security-write-image-proxy": "critical",
    "rules-rollout-review-refund-fails-open": "critical",
    "rules-rollout-review-unflagged-entry-point": "critical",
    "rules-github-actions-write-persist-credentials": "critical",
    # Production breaks, data is silently dropped, or a reviewer is misled.
    "rules-integrations-write-webhook-dedupe": "high",
    "rules-react-review-radio-change-vote": "high",
    "rules-react-review-cleared-draft-on-send": "high",
    "rules-code-hygiene-review-reasonless-disable": "high",
    "rules-rollout-review-cached-kill-switch": "high",
    "rules-observability-review-metric-user-tag": "high",
    "rules-observability-review-empty-query-as-absence": "high",
    "rules-testing-review-real-email-fixture": "high",
    "rules-testing-review-lowered-coverage-floor": "high",
    "rules-postgresql-review-pool-self-deadlock": "high",
    "rules-postgresql-review-parent-key-update": "high",
    "rules-postgresql-review-long-identifier": "high",
    "rules-queue-review-entity-only-dedup-id": "high",
    "rules-queue-review-held-connection-concurrency": "high",
    "rules-queue-review-job-self-overlap": "high",
    "rules-queue-write-bounded-sweep": "high",
    "rules-infra-review-grant-and-use-same-apply": "high",
    "rules-infra-review-in-process-cron": "high",
    "rules-infra-review-liveness-checks-database": "high",
    "rules-github-actions-review-path-filter-required": "high",
    "rules-dependency-review-exports-outside-files": "high",
    "rules-dependency-review-undeclared-import": "high",
    "rules-native-app-review-async-void-command": "high",
    # Style, wording, or a cost that is easy to see in review.
    "rules-postgresql-review-duplicate-row-lookup": "low",
    "rules-postgresql-review-narrow-view-lookup": "low",
    "rules-rust-write-regex-hoisted": "low",
    "rules-code-hygiene-review-narrating-comments": "low",
    "rules-testing-write-error-text": "low",
}

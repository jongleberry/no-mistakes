`test-no-unmocked-dynamic-imports` at `low` accepts only a top-level static
import, a `vi.mock` or `jest.mock` call, or a literal `require()` in setup
files; other setup-reachability shapes follow `unanalyzable`.

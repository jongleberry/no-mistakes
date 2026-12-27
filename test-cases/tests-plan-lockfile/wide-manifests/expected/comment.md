# 🧪 Test Impact Analysis

## Selected Tests (Total: 1)

| Test File | Confidence | Reason / Impact Chain |
| --- | --- | --- |
| `packages/app/src/shared.test.ts` | 🟢 High | Connected to `packages/api/package.json` via:<br>`@fixture/extra ➔ packages/api/src/index.ts ➔ packages/app/src/shared.test.ts`<br><br>Connected to `packages/api/package.json` via:<br>`@fixture/kit ➔ packages/api/src/index.ts ➔ packages/app/src/shared.test.ts`<br><br>Connected to `packages/app/package.json` via:<br>`@fixture/extra ➔ packages/app/src/index.ts ➔ packages/app/src/shared.test.ts`<br><br>Connected to `packages/app/package.json` via:<br>`@fixture/kit ➔ packages/app/src/index.ts ➔ packages/app/src/shared.test.ts`<br><br>Connected to `packages/web/package.json` via:<br>`@fixture/extra ➔ packages/web/src/index.ts ➔ packages/app/src/shared.test.ts`<br><br>Connected to `packages/web/package.json` via:<br>`@fixture/kit ➔ packages/web/src/index.ts ➔ packages/app/src/shared.test.ts` |

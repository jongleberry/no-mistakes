import { describeLedger } from "../../../libs/ledger/src/ledger.service";

it("describes the ledger", () => {
  expect(describeLedger()).toContain("ledger:");
});

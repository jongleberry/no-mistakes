import { describeLedger } from "../../../libs/ledger/src/ledger.service";

export const flag = describeLedger() !== "";

import { locale } from "canvas-kit/root-params";
import * as shortMod from "canvas-kit/shorthand";
import query from "canvas-kit/doc.gql";
import ledgerQuery from "ledger-sdk/doc.gql";
import { missing } from "canvas-kit/missing";
import { augmented } from "canvas-kit/augmented";
import { badWild } from "canvas-kit/aXbYc";
import { missingLedger } from "ledger-sdk/missing";
export const used = [locale, shortMod, query, ledgerQuery, missing, augmented, badWild, missingLedger];

import { patchedRepo, safeNoop } from "./sink.mjs";

patchedRepo.save = safeNoop;

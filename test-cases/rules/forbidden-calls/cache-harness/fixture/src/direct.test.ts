import { cache, clock } from "./runtime";

clock.freeze();
cache.evict("sample");

import { indirect, earlyViaHelper, omittedViaHelper } from "./shelf";
export function read() { return indirect(); }
export function readEarly() { return earlyViaHelper(); }
export function readOmitted() { return omittedViaHelper(); }

import "reef/tide";
import type Tide = require("reef/tide");
import type TideNote = require("reef/tide-types");
import tideVal = require("reef/tide-types");
import type Beacon = require("#beacon");
import "#beacon";
export type Uses = [Tide.Tide, TideNote.TideNote, Beacon];
export const used = tideVal;

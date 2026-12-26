import fs from "node:fs";
import fakePkg from "fake-pkg";
import React from "react";
import { coreValue } from "./core";

export const consumerValue = coreValue + Number(Boolean(fs && fakePkg && React));

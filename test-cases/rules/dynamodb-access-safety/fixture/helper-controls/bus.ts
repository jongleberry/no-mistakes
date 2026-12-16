import { createBus, buildCommand } from "./messages";
createBus().send(buildCommand());

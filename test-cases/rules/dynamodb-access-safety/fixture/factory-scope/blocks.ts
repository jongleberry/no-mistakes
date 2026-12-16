import client, { makeClient, makeCommand, command } from "./provider";
makeClient().send(makeCommand());
client().send(command());

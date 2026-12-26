export default {
  projects: [
    { name: "old", ...{ name: process.env.OSPREY_SETUP }, testDir: "start" },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};

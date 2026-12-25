// Run with: node --test tools/heavy-slot.test.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const tool = fileURLToPath(new URL("heavy-slot.mjs", import.meta.url));
const env = { ...process.env, BROWSER_SLOTS: "2", SLOT_PORT: "47900", HEAVY_SLOT: "" };
const start = (...command) => spawn(process.execPath, [tool, ...command], { env });
const node = (code) => [process.execPath, "-e", code];

test("runs no more jobs at once than there are slots", async () => {
  let running = 0;
  let most = 0;
  const jobs = Array.from({ length: 6 }, () => {
    const job = start(...node("console.log('+'); setTimeout(() => console.log('-'), 300)"));
    job.stdout.on("data", (text) => {
      for (const mark of String(text).trim().split("\n")) running += mark === "+" ? 1 : -1;
      most = Math.max(most, running);
    });
    return once(job, "close");
  });
  await Promise.all(jobs);
  assert.equal(most, 2);
});

test("passes on the exit code", async () => {
  assert.equal((await once(start(...node("process.exit(3)")), "close"))[0], 3);
});

test("a job inside a job does not wait for a second slot", async () => {
  const nested = [process.execPath, tool, ...node("process.exit(4)")];
  const both = [start(...nested), start(...nested)].map((job) => once(job, "close"));
  assert.deepEqual((await Promise.all(both)).map(([code]) => code), [4, 4]);
});

test("a killed job gives its slot back", async () => {
  const stuck = [start(...node("setInterval(() => {}, 1000)")), start(...node("setInterval(() => {}, 1000)"))];
  await new Promise((done) => setTimeout(done, 700));
  const next = start(...node("process.exit(0)"));
  for (const job of stuck) job.kill("SIGTERM");
  assert.equal((await once(next, "close"))[0], 0);
});

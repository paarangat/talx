// Agents from several projects share one computer, and each browser or build can need
// 1 GB or more. This waits for one of a few machine-wide slots, then runs the command:
//   node tools/heavy-slot.mjs node shot.mjs /pricing
// A slot is a local port: the system frees it when this process ends, even if killed.
// Other projects on the machine use the same ports, so keep the numbers as they are.
import { spawn } from "node:child_process";
import { createServer } from "node:net";
import { constants, totalmem } from "node:os";

const [command, ...args] = process.argv.slice(2);
if (!command) {
  console.error("Usage: node tools/heavy-slot.mjs <command> [arguments]");
  process.exit(2);
}
const slots = Number(process.env.BROWSER_SLOTS) || Math.max(1, Math.round(totalmem() / 4 / 2 ** 30));
const firstPort = Number(process.env.SLOT_PORT) || 47800; // only the test changes this

const take = (port) =>
  new Promise((done) => {
    const server = createServer();
    // Only a port in use means a busy slot. If ports are off limits, carry on without one.
    server.once("error", (error) => done(error.code !== "EADDRINUSE"));
    server.listen(port, "127.0.0.1", () => {
      server.unref();
      done(true);
    });
  });
async function anySlot() {
  for (let i = 0; i < slots; i++) if (await take(firstPort + i)) return true;
  return false;
}

// A heavy command started by another one already has a slot. Waiting for a second could hang both.
if (!process.env.HEAVY_SLOT) {
  for (let tries = 0; !(await anySlot()); tries++) {
    if (!tries) console.error(`All ${slots} heavy-job slots are in use. Waiting for one; this is not a hang.`);
    await new Promise((done) => setTimeout(done, 500));
  }
}

const child = spawn(command, args, { stdio: "inherit", env: { ...process.env, HEAVY_SLOT: "1" } });
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => child.kill(signal));
child.on("error", (error) => {
  console.error(error.message);
  process.exit(127);
});
child.on("exit", (code, signal) => process.exit(code ?? 128 + constants.signals[signal]));

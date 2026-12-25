import { spawn } from "node:child_process";
import process from "node:process";

/** The pooled rows of every case go directly from one program to the other, so no file with data stays. */
const lab = spawn("cargo", ["run", "--quiet", "--locked", "-p", "guild-lab", "--", "oracle"], {
  stdio: ["ignore", "pipe", "inherit"],
});
const oracle = spawn("uv", ["run", "--locked", "--project", "tools/oracle", "tools/oracle/oracle.py"], {
  stdio: ["pipe", "inherit", "inherit"],
});
// The oracle can stop before it reads everything. Its exit code tells the reason.
oracle.stdin.on("error", () => undefined);
lab.stdout.pipe(oracle.stdin);

function finished(program: typeof lab | typeof oracle): Promise<boolean> {
  return new Promise((resolve, reject) => {
    program.on("error", reject);
    program.on("close", (code) => {
      resolve(code === 0);
    });
  });
}

const results = await Promise.all([finished(lab), finished(oracle)]);
process.exitCode = results.every(Boolean) ? 0 : 1;

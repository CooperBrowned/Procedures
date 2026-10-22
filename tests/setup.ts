// Starts an isolated `wrangler dev` for the API integration suite: a fresh temp D1/R2 state,
// migrations applied, and only the fake values in tests/test.env (never .dev.vars).
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { TestProject } from 'vitest/node';

export const PORT = 8799;
const ROOT = join(import.meta.dirname, '..');
// Run wrangler's JS entry with this Node directly: no shell, so no argument-quoting issues.
const WRANGLER = join(ROOT, 'node_modules', 'wrangler', 'bin', 'wrangler.js');

declare module 'vitest' {
  export interface ProvidedContext {
    persistDir: string;
  }
}

function wrangler(args: string[]) {
  execFileSync(process.execPath, [WRANGLER, ...args], { cwd: ROOT, stdio: 'ignore' });
}

function killTree(proc: ChildProcess) {
  if (proc.pid === undefined || proc.exitCode !== null) return;
  try {
    if (process.platform === 'win32') execFileSync('taskkill', ['/pid', String(proc.pid), '/T', '/F'], { stdio: 'ignore' });
    else process.kill(-proc.pid, 'SIGTERM');
  } catch {
    // already gone
  }
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function waitForHealth(proc: ChildProcess, log: () => string) {
  const deadline = Date.now() + 180_000;
  while (Date.now() < deadline) {
    if (proc.exitCode !== null) throw new Error(`wrangler dev exited early:\n${log()}`);
    try {
      if ((await fetch(`http://localhost:${PORT}/api/health`)).ok) return;
    } catch {
      // not up yet
    }
    await sleep(1000);
  }
  throw new Error(`wrangler dev did not become healthy:\n${log()}`);
}

/** Windows keeps workerd's SQLite files locked for a moment after the process dies. */
async function removeDir(dir: string) {
  for (let attempt = 0; attempt < 20; attempt++) {
    try {
      rmSync(dir, { recursive: true, force: true });
      return;
    } catch {
      await sleep(500);
    }
  }
  console.warn(`could not remove ${dir}; delete it manually`);
}

export default async function setup(project: TestProject) {
  const persistDir = mkdtempSync(join(tmpdir(), 'procedures-it-'));
  wrangler(['d1', 'migrations', 'apply', 'procedures', '--local', '--persist-to', persistDir]);

  let output = '';
  const proc = spawn(
    process.execPath,
    [
      WRANGLER,
      'dev',
      '--port',
      String(PORT),
      '--env-file',
      join('tests', 'test.env'),
      '--persist-to',
      persistDir,
      '--show-interactive-dev-session=false',
    ],
    { cwd: ROOT, detached: process.platform !== 'win32', stdio: ['ignore', 'pipe', 'pipe'] },
  );
  proc.stdout?.on('data', (d) => (output += d));
  proc.stderr?.on('data', (d) => (output += d));

  try {
    await waitForHealth(proc, () => output);
  } catch (e) {
    killTree(proc);
    throw e;
  }
  project.provide('persistDir', persistDir);

  return async () => {
    killTree(proc);
    await removeDir(persistDir);
  };
}

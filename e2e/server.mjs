// Starts a throwaway Worker for the browser tests: fresh local D1/R2 state, fake config from
// tests/test.env, test sign-in enabled (localhost only).
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const wrangler = join(root, 'node_modules', 'wrangler', 'bin', 'wrangler.js');
const port = process.env.E2E_PORT ?? '8797';
const dir = mkdtempSync(join(tmpdir(), 'procedures-e2e-'));

execFileSync(process.execPath, [wrangler, 'd1', 'migrations', 'apply', 'procedures', '--local', '--persist-to', dir], { cwd: root, stdio: 'ignore' });
const child = spawn(
  process.execPath,
  [wrangler, 'dev', '--port', port, '--env-file', join('tests', 'test.env'), '--var', `APP_ORIGIN:http://localhost:${port}`, '--persist-to', dir, '--show-interactive-dev-session=false'],
  { cwd: root, stdio: 'inherit' },
);
for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => child.kill());
child.on('exit', (code) => process.exit(code ?? 0));

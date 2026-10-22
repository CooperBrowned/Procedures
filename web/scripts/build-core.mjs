// Builds procedures-core for the browser: crates/client → web/src/lib/core/pkg (gitignored).
// Needs Rust with the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.129 on PATH
// (`cargo install wasm-bindgen-cli --version 0.2.129 --locked`).
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const out = join(root, 'web', 'src', 'lib', 'core', 'pkg');
const wasm = join(root, 'target', 'wasm32-unknown-unknown', 'release', 'procedures_client.wasm');

const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit' });

run('cargo', ['build', '-p', 'procedures-client', '--release', '--target', 'wasm32-unknown-unknown']);
if (!existsSync(wasm)) throw new Error(`missing ${wasm}`);
mkdirSync(out, { recursive: true });
run('wasm-bindgen', [wasm, '--target', 'web', '--out-dir', out, '--out-name', 'procedures_core']);
console.log(`core wasm → ${out}`);

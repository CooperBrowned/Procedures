import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { describe, expect, it } from 'vitest';

// M19: rehearse the production upgrade. A database as the M9 deployment left it (migrations
// 0001–0003) with representative data is taken through every later migration, and nothing is
// lost or left without a workspace. D1 is SQLite, so this runs the same SQL in Node's SQLite.

const DIR = join(__dirname, '..', 'migrations');
const files = readdirSync(DIR)
  .filter((f) => /^\d{4}_.*\.sql$/.test(f))
  .sort();
const run = (db: DatabaseSync, name: string) => db.exec(readFileSync(join(DIR, name), 'utf8'));

const T = 1_790_000_000_000;

function legacy(): DatabaseSync {
  const db = new DatabaseSync(':memory:');
  db.exec('PRAGMA foreign_keys = ON');
  for (const f of files.filter((f) => f < '0004')) run(db, f);
  const t = T;
  const ins = (sql: string, ...args: (string | number | null)[]) => db.prepare(sql).run(...args);
  ins('INSERT INTO orgs (id, name, created_ms) VALUES (?, ?, ?)', 'org1', 'UMD', t);
  for (const [id, name] of [
    ['u1', 'Ada'],
    ['u2', 'Ben'],
    ['u3', 'Cy'],
  ]) {
    ins(
      'INSERT INTO users (id, google_sub, email, email_domain, display_name, org_id, created_ms, last_login_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
      id!,
      `sub-${id}`,
      `${id}@example.test`,
      'example.test',
      name!,
      'org1',
      t,
      t,
    );
  }
  const folder = (id: string, parent: string | null, owner: string) =>
    ins('INSERT INTO folders (id, name, parent_id, owner_id, created_ms, updated_ms) VALUES (?, ?, ?, ?, ?, ?)', id, id, parent, owner, t, t);
  // Ada's tree, 32 deep, with a subfolder Ben made inside it (shared to him as editor).
  folder('a0', null, 'u1');
  for (let i = 1; i < 32; i++) folder(`a${i}`, `a${i - 1}`, 'u1');
  folder('b-in-a', 'a3', 'u2');
  folder('b0', null, 'u2');
  const proc = (id: string, folderId: string | null, owner: string) =>
    ins('INSERT INTO procedures (id, title, folder_id, owner_id, created_ms, updated_ms) VALUES (?, ?, ?, ?, ?, ?)', id, id, folderId, owner, t, t);
  proc('p-root-a', null, 'u1');
  proc('p-deep', 'a31', 'u1');
  proc('p-ben-in-a', 'b-in-a', 'u2');
  proc('p-ben', 'b0', 'u2');
  proc('p-ben-root', null, 'u2');
  const grant = (id: string, type: string, res: string, kind: string, subject: string, role: string) =>
    ins('INSERT INTO grants (id, resource_type, resource_id, subject_kind, subject_id, role, created_by, created_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?)', id, type, res, kind, subject, role, 'u1', t);
  grant('g1', 'folder', 'a0', 'user', 'u2', 'editor');
  grant('g2', 'procedure', 'p-root-a', 'org', 'org1', 'viewer');
  grant('g3', 'procedure', 'p-root-a', 'email', 'pending@example.test', 'viewer');
  ins(
    "INSERT INTO revisions (id, procedure_id, letter_index, letter, state, content_json, content_hash, created_by, created_ms, locked_by, locked_ms) VALUES ('r1', 'p-deep', 0, 'A', 'locked', '{}', 'h', 'u1', ?, 'u1', ?)",
    t,
    t,
  );
  ins("INSERT INTO runs (id, procedure_id, revision_id, content_hash, name, state, created_by, created_ms, updated_ms, number) VALUES ('run1', 'p-deep', 'r1', 'h', 'Run 1', 'open', 'u1', ?, ?, 1)", t, t);
  const log = (actor: string, action: string, type: string, target: string, proc: string | null, ms: number) =>
    ins('INSERT INTO audit_log (ts_ms, actor_user_id, action, target_type, target_id, procedure_id) VALUES (?, ?, ?, ?, ?, ?)', ms, actor, action, type, target, proc);
  log('u2', 'procedure.renamed', 'procedure', 'p-ben', 'p-ben', t + 5);
  log('u2', 'procedure.described', 'procedure', 'p-ben', 'p-ben', t + 9);
  log('u3', 'revision.exported', 'revision', 'r1', 'p-deep', t + 7);
  log('u2', 'run.assigned', 'run', 'run1', 'p-deep', t + 3);
  return db;
}

const count = (db: DatabaseSync, table: string) => (db.prepare(`SELECT COUNT(*) AS n FROM ${table}`).get() as { n: number }).n;

describe('Production upgrade (M19)', () => {
  it('every migration after 0003 applies to a populated database, and nothing is lost or homeless', () => {
    const db = legacy();
    const before = Object.fromEntries(['users', 'folders', 'procedures', 'grants', 'revisions', 'runs'].map((t) => [t, count(db, t)]));
    const later = files.filter((f) => f >= '0004');
    expect(later[0]).toBe('0004_workspaces.sql');
    for (const f of later) run(db, f);

    // Nothing lost (0012 adds grants: what folders gave, now on their procedures).
    for (const [t, n] of Object.entries(before)) expect(count(db, t), t).toBe(t === 'grants' ? n + 2 : n);
    // WS-03: a personal workspace, with its owner as the only member and an admin, for each
    // user with something of their own at the top level. Cy has nothing, so gets none.
    const personal = db.prepare('SELECT w.personal_owner_id AS owner, m.user_id AS member, m.role FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id ORDER BY owner').all();
    expect(personal).toEqual([
      { owner: 'u1', member: 'u1', role: 'admin' },
      { owner: 'u2', member: 'u2', role: 'admin' },
    ]);
    expect(count(db, "workspace_members WHERE user_id = 'u3'")).toBe(0);
    // WS-01: everything has a workspace: top-level items their owner's, nested items their top
    // folder's (Ben's folder inside Ada's tree stays with Ada's tree).
    const ws = (owner: string) => (db.prepare('SELECT id FROM workspaces WHERE personal_owner_id = ?').get(owner) as { id: string }).id;
    expect(count(db, 'folders WHERE workspace_id IS NULL')).toBe(0);
    expect(count(db, 'procedures WHERE workspace_id IS NULL')).toBe(0);
    const where = (table: string, id: string) => (db.prepare(`SELECT workspace_id AS w FROM ${table} WHERE id = ?`).get(id) as { w: string }).w;
    expect(where('folders', 'a31')).toBe(ws('u1'));
    expect(where('folders', 'b-in-a')).toBe(ws('u1'));
    expect(where('folders', 'b0')).toBe(ws('u2'));
    expect(where('procedures', 'p-deep')).toBe(ws('u1'));
    expect(where('procedures', 'p-ben-in-a')).toBe(ws('u1'));
    expect(where('procedures', 'p-ben')).toBe(ws('u2'));
    expect(where('procedures', 'p-root-a')).toBe(ws('u1'));
    expect(where('procedures', 'p-ben-root')).toBe(ws('u2'));
    // Grants, revisions and runs are kept; the later tables exist.
    expect(db.prepare("SELECT id, subject_kind, subject_id FROM grants WHERE id LIKE 'g_' ORDER BY id").all()).toEqual([
      { id: 'g1', subject_kind: 'user', subject_id: 'u2' },
      { id: 'g2', subject_kind: 'org', subject_id: 'org1' },
      { id: 'g3', subject_kind: 'email', subject_id: 'pending@example.test' },
    ]);
    // PROC-03 (0012): folders are retired, unused and kept. What they gave is now on each
    // procedure: Ada's share of her tree with Ben reaches p-deep, and Ada (owner of the folders
    // around Ben's p-ben-in-a) edits it. Nobody gets a share of their own procedure.
    expect(count(db, 'procedures WHERE folder_id IS NOT NULL')).toBe(0);
    expect(count(db, 'folders WHERE inactive = 0')).toBe(0);
    expect(
      db.prepare("SELECT resource_id, subject_kind, subject_id, role FROM grants WHERE resource_type = 'procedure' AND id NOT LIKE 'g_' ORDER BY resource_id").all(),
    ).toEqual([
      { resource_id: 'p-ben-in-a', subject_kind: 'user', subject_id: 'u1', role: 'editor' },
      { resource_id: 'p-deep', subject_kind: 'user', subject_id: 'u2', role: 'editor' },
    ]);
    expect(count(db, 'procedures WHERE category_id IS NOT NULL')).toBe(0);
    expect(count(db, 'runs WHERE category_id IS NOT NULL')).toBe(0);
    expect(count(db, 'image_ws_refs')).toBe(0);
    expect(count(db, 'qr_codes')).toBe(0);
    expect(count(db, 'views')).toBe(0);
    // UI-08: who edited what, from the audit log and the runs (an export isn't an edit).
    expect(db.prepare('SELECT kind, id, user_id, ms FROM edits ORDER BY kind, id, user_id').all()).toEqual([
      { kind: 'procedure', id: 'p-ben', user_id: 'u2', ms: T + 9 },
      { kind: 'run', id: 'run1', user_id: 'u1', ms: T },
      { kind: 'run', id: 'run1', user_id: 'u2', ms: T + 3 },
    ]);
    // WS-09 still holds after the upgrade.
    expect(() => db.exec(`DELETE FROM workspaces WHERE id = '${ws('u2')}'`)).toThrow(/never deleted/);
  });
});

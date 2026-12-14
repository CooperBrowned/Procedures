// Markdown export and import (EXP-01..06). Rendering happens here, with the same Rust renderer
// the server's import parser is tested against; the server only records exports (AUD-01) and
// validates imports (SEC-04).

import { strFromU8, strToU8, unzipSync, zipSync } from 'fflate';
import { renderMarkdown, type ExportMeta } from './core';
import { numbered, type NodeDef, type RevisionContent } from './editor/content';
import type { RevisionDetail } from './editor/revisions';
import { sha256 } from './images/process';
import type { History, RunDetail, VerificationState } from './run/api';
import type { StoredEvent } from './run/events';
import { runSerial, runTitle } from './run/title';

export type ExportFormat = 'zip' | 'md';

const IMAGE_RE = /\/api\/images\/sha256:([0-9a-f]{64})/g;

/** RFC 3339 with the device's offset, e.g. 2026-10-21T19:20:00-04:00. */
export function isoLocal(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, '0');
  const off = -d.getTimezoneOffset();
  const sign = off >= 0 ? '+' : '-';
  return (
    `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}` +
    `${sign}${pad(off / 60)}:${pad(off % 60)}`
  );
}

function fileName(title: string, suffix: string, ext: string): string {
  const base = `${title} ${suffix}`.replace(/[\\/:*?"<>|\x00-\x1f]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 120);
  return `${base || 'procedure'}.${ext}`;
}

function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

const links = (format: ExportFormat) =>
  format === 'zip' ? { prefix: 'images/', suffix: '.jpg' } : { prefix: `${location.origin}/api/images/sha256:`, suffix: '' };

/** Every image the content and extra Markdown refer to, by hex. */
function imagesOf(content: RevisionContent, extra = ''): string[] {
  const found = new Set<string>();
  for (const { node } of numbered(content)) {
    for (const img of node.images) found.add(img.sha256.replace(/^sha256:/, ''));
    for (const m of node.instructions.matchAll(IMAGE_RE)) found.add(m[1]!);
  }
  for (const m of extra.matchAll(/images\/([0-9a-f]{64})\.jpg/g)) found.add(m[1]!);
  return [...found];
}

/** EXP-03: `.md` alone, or a `.zip` with the `.md` and an `images/` folder. */
async function save(md: string, content: RevisionContent, extraImages: string, format: ExportFormat, name: string) {
  if (format === 'md') {
    download(new Blob([md], { type: 'text/markdown;charset=utf-8' }), `${name}.md`);
    return;
  }
  const files: Record<string, Uint8Array> = { [`${name}.md`]: strToU8(md) };
  for (const hex of imagesOf(content, extraImages)) {
    const res = await fetch(`/api/images/sha256:${hex}`, { credentials: 'same-origin' });
    if (res.ok) files[`images/${hex}.jpg`] = new Uint8Array(await res.arrayBuffer());
  }
  download(new Blob([zipSync(files, { level: 0 })], { type: 'application/zip' }), `${name}.zip`);
}

async function recordExport(kind: 'revisions' | 'runs', id: string, format: ExportFormat) {
  await fetch(`/api/${kind}/${encodeURIComponent(id)}/exported?format=${format}`, { method: 'POST', credentials: 'same-origin' }).catch(() => {});
}

// ---- Revision export (EXP-01) -----------------------------------------------------------------

export async function exportRevision(rev: RevisionDetail, description: string, format: ExportFormat) {
  const meta: ExportMeta = {
    kind: 'revision',
    procedure: rev.procedure_title,
    description,
    revision: rev.letter,
    locked: rev.locked_ms ? isoLocal(rev.locked_ms) : null,
    hash: rev.content_hash,
  };
  const md = await renderMarkdown(meta, rev.content, links(format));
  await save(md, rev.content, '', format, fileName(rev.procedure_title, `Rev ${rev.letter}`, 'md').slice(0, -3));
  await recordExport('revisions', rev.id, format);
}

// ---- Run export (EXP-02) ----------------------------------------------------------------------

const quote = (s: string) => JSON.stringify(s);

export async function exportRun(detail: RunDetail, history: History, people: Record<string, string>, format: ExportFormat) {
  const { run, summary } = detail;
  const st = run.state;
  const name = (id: string | null | undefined) => (id ? (people[id] ?? 'Someone') : '');
  const byId = new Map<string, StoredEvent>(history.events.map((e) => [e.id, e]));
  const when = (ms: number) => isoLocal(ms);
  const img = (sha: string) => {
    const hex = sha.replace(/^sha256:/, '');
    return format === 'zip' ? `images/${hex}.jpg` : `${location.origin}/api/images/sha256:${hex}`;
  };

  const nodes: Record<string, string> = {};
  let extraImages = '';
  const block = (node: NodeDef) => {
    const s = st.nodes[node.id] ?? { status: 'unresolved' };
    const lines = ['```result', `status: ${s.status}`];
    if (s.status !== 'unresolved') lines.push(`by: ${quote(name(s.by))}`, `at: ${when(s.hlc.ms)}`);
    if (s.status === 'skipped') lines.push(`skip_reason: ${quote(s.reason)}`);
    const flags = run.issues.filter((i) => 'node_id' in i && i.node_id === node.id).map((i) => i.kind);
    if (flags.length) lines.push(`flags: [${[...new Set(flags)].join(', ')}]`);
    for (const v of node.verifications) {
      const vs: VerificationState | undefined = st.verifications[v.id];
      const last = vs?.last_event ? byId.get(vs.last_event) : undefined;
      lines.push(`- label: ${quote(v.label)}`, `  type: ${v.kind.type}`);
      if (v.kind.type === 'checkbox') lines.push(`  value: ${vs?.checked ?? false}`);
      if (v.kind.type === 'number') lines.push(`  value: ${vs?.number ?? 'null'}${v.kind.unit ? `\n  unit: ${quote(v.kind.unit)}` : ''}`);
      if (v.kind.type === 'text') lines.push(`  value: ${quote(vs?.text ?? '')}`);
      if (v.kind.type === 'part') lines.push(`  parts: [${(vs?.parts ?? []).map((p) => quote(`${p.item_id ?? p.code ?? ''} × ${p.qty}`)).join(', ')}]`);
      if (v.kind.type === 'image') {
        lines.push(`  images: [${(vs?.images ?? []).map((a) => quote(img(a.image.sha256))).join(', ')}]`);
        for (const a of vs?.images ?? []) extraImages += ` ${img(a.image.sha256)}`;
      }
      if (last) lines.push(`  by: ${quote(name(last.actor_user_id))}`, `  at: ${when(last.wall_ms)}`);
    }
    lines.push('```');
    const comments = Object.values(st.comments).filter((c) => c.node_id === node.id);
    if (comments.length) {
      lines.push('', '#### Comments', '');
      for (const c of comments) {
        const ev = byId.get(c.id);
        const text = c.hidden ? '*(hidden)*' : (c.versions.at(-1) ?? '').replace(/\n/g, '\n  ');
        lines.push(`- **${name(c.by)}**${ev ? `, ${when(ev.wall_ms)}` : ''}${c.versions.length > 1 ? ' (edited)' : ''}: ${text}`);
        for (const a of c.images) {
          lines.push(`  ![Comment photo](${img(a.sha256)})`);
          extraImages += ` ${img(a.sha256)}`;
        }
      }
    }
    nodes[node.id] = lines.join('\n');
  };
  for (const { node } of numbered(run.content)) block(node);

  const describe = (e: StoredEvent) => {
    const labels = [...(e.stored_labels ?? []), ...(history.labels[e.id] ?? [])];
    const status = e.status.status === 'rejected' ? ` — rejected: ${e.status.reason}` : '';
    return `| ${when(e.wall_ms)} | ${name(e.actor_user_id)} | \`${e.type}\` | \`${JSON.stringify(e.payload).replace(/\|/g, '\\|')}\` | ${labels.join(', ')}${status} |`;
  };
  const head = '| When | Who | Event | Details | Flags |\n|---|---|---|---|---|';
  const post = st.post_completion.map((id) => byId.get(id)).filter((e): e is StoredEvent => !!e);
  const tail = [
    '## History',
    '',
    history.chain.ok ? `Hash chain verified; head ${history.chain.head}.` : `Hash chain broken at event ${history.chain.broken_at}.`,
    '',
    head,
    ...history.events.map(describe),
    '',
    '## Post-completion submissions',
    '',
    ...(post.length ? [head, ...post.map(describe)] : ['None.']),
  ].join('\n');

  const meta: ExportMeta = {
    kind: 'run',
    procedure: summary.procedure_title,
    revision: summary.letter,
    hash: run.content_hash,
    extra: [
      ['run', runSerial(summary)],
      ['run_number', summary.number === null ? '' : String(summary.number)],
      ['run_name', st.name],
      ['created_by', summary.creator_name],
      ['created', when(summary.created_ms)],
      ['deadline', st.deadline ? `${isoLocal(st.deadline.utc_ms)} (${st.deadline.tz})` : ''],
      ['assignees', st.assignees.map(name).join(', ')],
      ['state', st.completion ? 'completed' : 'open'],
      ['completed_by', st.completion ? name(st.completion.by) : ''],
      ['completed', st.completion ? when(st.completion.hlc.ms) : ''],
      ['issues', String(run.issues.length)],
    ],
  };
  const md = await renderMarkdown(meta, run.content, links(format), { nodes, tail });
  await save(md, run.content, extraImages, format, fileName(runTitle({ ...summary, procedure_title: '' }, st.name).trim(), '', 'md').slice(0, -3));
  await recordExport('runs', run.run_id, format);
}

// ---- Import (EXP-04..06) ----------------------------------------------------------------------

export interface ImportError {
  line: number;
  message: string;
}

export class ImportFailed extends Error {
  constructor(
    message: string,
    readonly errors: ImportError[] = [],
  ) {
    super(message);
  }
}

export interface ImportResult {
  id: string;
  letter: string;
  /** Images the file refers to that couldn't be found or uploaded. */
  missing: number;
}

export async function imageSize(blob: Blob): Promise<{ width: number; height: number }> {
  try {
    const bmp = await createImageBitmap(blob);
    const size = { width: bmp.width, height: bmp.height };
    bmp.close();
    return size;
  } catch {
    return { width: 0, height: 0 };
  }
}

/** Import a `.md` or `.zip` export as a new procedure (Rev A draft). */
export async function importFile(file: File, workspaceId: string | null = null, categoryId: string | null = null): Promise<ImportResult> {
  let md: string;
  const images = new Map<string, Uint8Array>();
  if (/\.zip$/i.test(file.name) || file.type === 'application/zip') {
    let entries: Record<string, Uint8Array>;
    try {
      entries = unzipSync(new Uint8Array(await file.arrayBuffer()));
    } catch {
      throw new ImportFailed('That zip file is damaged or not a zip file.');
    }
    const mdName = Object.keys(entries).find((n) => /\.md$/i.test(n) && !n.includes('/'));
    if (!mdName) throw new ImportFailed('The zip has no .md file at its top level.');
    md = strFromU8(entries[mdName]!);
    for (const [n, bytes] of Object.entries(entries)) {
      const m = /^images\/([0-9a-f]{64})\.(jpe?g|png|webp)$/.exec(n);
      if (m) images.set(m[1]!, bytes);
    }
  } else {
    md = await file.text();
  }

  // PROC-03: filed under the category being browsed.
  const p = new URLSearchParams();
  if (workspaceId) p.set('workspace_id', workspaceId);
  if (categoryId) p.set('category_id', categoryId);
  const q = p.toString() ? `?${p}` : '';
  const res = await fetch(`/api/import${q}`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'text/markdown; charset=utf-8' }, body: md });
  const body = await res.json().catch(() => null);
  if (!res.ok) throw new ImportFailed(body?.error ?? res.statusText, body?.errors ?? []);
  const { id, letter, missing_images } = body as { id: string; letter: string; missing_images: string[] };

  // Upload what the server doesn't have yet, checking each file is the image it claims to be.
  let missing = 0;
  for (const sha of missing_images) {
    const hex = sha.replace(/^sha256:/, '');
    const bytes = images.get(hex);
    const blob = bytes ? new Blob([bytes as BlobPart], { type: 'image/jpeg' }) : null;
    if (!blob || (await sha256(blob)) !== sha) {
      missing++;
      continue;
    }
    const { width, height } = await imageSize(blob);
    const params = new URLSearchParams({ procedure_id: id, variant: 'compressed', sha256: sha, width: String(width), height: String(height) });
    const up = await fetch(`/api/images?${params}`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'image/jpeg' }, body: blob }).catch(() => null);
    if (!up?.ok) missing++;
  }
  return { id, letter, missing };
}

import { workspaces } from '../api';
import { router } from '../router.svelte';
import { confirmAction, feedback } from '../ui/feedback.svelte';
import { current } from './current.svelte';

/**
 * WS-03 (v0.4): a personal workspace is something you ask for. This is the one way to make one
 * (Welcome and All workspaces), and it says what it is first, so a team member who should be using
 * their team's invite link doesn't make one by mistake.
 */
export async function createPersonalWorkspace() {
  const ok = await confirmAction({
    title: 'Create a personal workspace?',
    message:
      'A personal workspace is private: only you can see it, nobody can join it, and it isn’t your team’s. If you’re here to work with a team, use the invite link they sent you instead.',
    confirmLabel: 'Create personal workspace',
  });
  if (!ok) return;
  try {
    const { id } = await workspaces.createPersonal();
    await current.load(true);
    current.visit(id);
    router.go(`/w/${id}`);
  } catch (e) {
    feedback.toast(e instanceof Error ? e.message : String(e));
  }
}

/** The invite token in whatever someone pasted: the whole link, or just the token. */
export function inviteToken(text: string): string | null {
  const t = text.trim();
  const m = /\/join\/([A-Za-z0-9_-]{8,})/.exec(t);
  if (m) return m[1]!;
  return /^[A-Za-z0-9_-]{16,}$/.test(t) ? t : null;
}

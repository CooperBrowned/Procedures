import { logout } from './api';
import { connection } from './connection.svelte';
import { clearAllCopies } from './offline/cache';
import { router } from './router.svelte';
import { session } from './session.svelte';
import { confirmAction, feedback } from './ui/feedback.svelte';

/** Sign out, from the account menu or Settings. */
export async function signOut() {
  // AUTH-08: warn before signing out with unsynced changes.
  if (connection.unsynced > 0) {
    const n = connection.unsynced;
    const ok = await confirmAction({
      title: 'Sign out with unsynced changes?',
      warning: `${n} unsynced change${n === 1 ? '' : 's'}`,
      message: 'These changes are only on this device. If you sign out now they may be lost.',
      confirmLabel: 'Sign out anyway',
      danger: true,
    });
    if (!ok) return;
  }
  try {
    await logout();
  } catch {
    // The session lives in a cookie only the server can end.
    feedback.toast(connection.online ? 'Couldn’t sign out. Try again.' : 'Signing out needs a connection. You’re still signed in.');
    return;
  }
  await clearAllCopies().catch(() => {});
  localStorage.removeItem('procedures.lastWorkspace');
  session.me = null;
  // Signing straight back in starts from the top, not from the page you left (sign out).
  router.go('/', { replace: true });
}

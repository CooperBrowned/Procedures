// App-wide confirmation dialogs and toasts. One look on phone and desktop, instead of the
// browser's own confirm() popups (UI-06: every irreversible action asks first).

export interface ConfirmOptions {
  title: string;
  message?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  /** Destructive or irreversible: red confirm button. */
  danger?: boolean;
  /** Big warning text shown above the message (REV-04 uses "THIS CANNOT BE UNDONE"). */
  warning?: string;
  /** Require ticking this box before the confirm button enables. */
  acknowledge?: string;
}

interface PendingConfirm extends ConfirmOptions {
  resolve: (ok: boolean) => void;
}

export interface ToastAction {
  label: string;
  run: () => void;
}

interface Toast {
  id: number;
  message: string;
  kind: 'info' | 'error';
  /** e.g. "Undo" after an action that can be reversed, instead of asking first. */
  action?: ToastAction;
}

const MAX_TOASTS = 2;

class Feedback {
  confirmation = $state<PendingConfirm | null>(null);
  toasts = $state<Toast[]>([]);
  private nextId = 1;

  confirm(options: ConfirmOptions): Promise<boolean> {
    this.confirmation?.resolve(false);
    return new Promise((resolve) => (this.confirmation = { ...options, resolve }));
  }

  answer(ok: boolean) {
    this.confirmation?.resolve(ok);
    this.confirmation = null;
  }

  toast(message: string, kind: Toast['kind'] = 'info', action?: ToastAction) {
    const id = this.nextId++;
    // Two at most: a stack of four covers what the page is showing (on a phone, the result
    // of the very action they report). An older note goes before an error does.
    const next = [...this.toasts, { id, message, kind, action }];
    while (next.length > MAX_TOASTS) {
      const i = next.findIndex((t) => t.kind !== 'error');
      next.splice(i >= 0 && i < next.length - 1 ? i : 0, 1);
    }
    this.toasts = next;
    setTimeout(() => this.dismiss(id), action ? 7000 : kind === 'error' ? 8000 : 4000);
  }

  /** A toast that ends what the others were about (a run completed): the notes before it, and
   *  their Undo, no longer apply. Errors stay. */
  settle(message: string) {
    this.toasts = this.toasts.filter((t) => t.kind === 'error');
    this.toast(message);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  /** Run an action; show its error as a toast instead of failing silently. */
  async attempt<T>(task: () => Promise<T>): Promise<T | undefined> {
    try {
      return await task();
    } catch (e) {
      this.toast(e instanceof Error ? e.message : String(e), 'error');
      return undefined;
    }
  }
}

export const feedback = new Feedback();
export const confirmAction = (o: ConfirmOptions) => feedback.confirm(o);
export const toast = (m: string, kind?: 'info' | 'error', action?: ToastAction) => feedback.toast(m, kind, action);

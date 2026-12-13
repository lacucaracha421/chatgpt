import { type ReactNode } from 'react';
import { XMarkIcon } from '@heroicons/react/24/outline';
import { Dialog, DialogDescription, IconButton } from './ui';
import { type Recurring } from '../src/notes/ledger/model';
import { RecurringEditor } from '../src/notes/ledger/LedgerEditors';
import { BackNavigationProvider, useBackRequest } from '../src/shared/navigation/BackNavigation';
import { useAndroidBack } from './cards/useAndroidBack';

type Saved = boolean | Promise<boolean>;

/** Let the shared dialogs unwind one at a time, including a delete prompt over the editor. */
function SheetBack() {
  const requestBack = useBackRequest();
  useAndroidBack(requestBack);
  return null;
}

/** The screen's save problem (limit or size); the sheet stays open with the typed input. */
function Sheet({ title, onClose, className, error, children }: { title: string; onClose(): void; className?: string; error?: string | null; children: ReactNode }) {
  return <BackNavigationProvider><SheetBack /><Dialog open title={title} onClose={onClose}><DialogDescription className="sr-only">내용을 고친 뒤 저장하세요.</DialogDescription>
    <div className={`library-sheet ledger-sheet${className ? ` ${className}` : ''}`}><span className="ledger-sheet__close"><IconButton label="닫기" icon={XMarkIcon} onClick={onClose} /></span>{error && <p className="notes-limit" role="alert">{error}</p>}{children}</div>
  </Dialog></BackNavigationProvider>;
}

export type LedgerItemPatch<T extends { id: string }> = Pick<T, 'id'> & Partial<T>;

/** Tablet frame for the shared subscription editor. */
export function RecurringSheet({ initial, order, error, onSave, onDelete, onClose }: { initial: Recurring | null; order: string; error?: string | null; onSave(item: LedgerItemPatch<Recurring>): Saved; onDelete?(): Saved; onClose(): void }) {
  return <Sheet title={initial?.name ?? '구독 추가'} onClose={onClose}><RecurringEditor initial={initial} error={error} onClose={onClose} onDelete={onDelete} onSave={patch => onSave({ ...(initial ? { id: initial.id } : { id: crypto.randomUUID(), order }), ...patch })} /></Sheet>;
}

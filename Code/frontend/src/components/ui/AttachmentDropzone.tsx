import React, { useRef, useState } from 'react';
import { Paperclip, Upload, X } from 'lucide-react';

export interface AttachmentDropzoneProps {
  /** Currently selected/staged File in form state, if any. */
  file?: File | null;
  /** Already-saved local file path (e.g., when editing an entry). */
  existingPath?: string | null;
  /** Called when a user picks, drops, or pastes a file. */
  onFileSelect: (file: File) => void;
  /** Called when user clicks Remove/Clear. */
  onClear?: () => void;
  /** Called when user clicks the existing file link to open it. */
  onOpenExisting?: (path: string) => void;
  /** Optional custom filename generator for pasted clipboard images. */
  makePasteFileName?: (mimeType: string) => string;
  /** Button label when compact (e.g. "Choose File"). */
  chooseLabel?: string;
  /** Primary title for tall/dropzone variant (e.g. "Drop file here or click to browse"). */
  titleText?: string;
  /** Secondary hint text (e.g. "Drag & drop, choose a file, or Ctrl+V to paste"). */
  hintText: string;
  /** Clear/Remove button label. */
  clearLabel?: string;
  /** Optional file input accept attribute. */
  accept?: string;
  /** Visual size variant: 'compact' for drawer forms, 'tall' for full tab dropzones. */
  variant?: 'compact' | 'tall';
  testId?: string;
  inputTestId?: string;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function extractFileName(filePath: string): string {
  const parts = filePath.split(/[\\/]/);
  return parts[parts.length - 1] || filePath;
}

export function AttachmentDropzone({
  file = null,
  existingPath = null,
  onFileSelect,
  onClear,
  onOpenExisting,
  makePasteFileName,
  chooseLabel = 'Choose File',
  titleText,
  hintText,
  clearLabel = 'Remove',
  accept,
  variant = 'compact',
  testId,
  inputTestId,
}: AttachmentDropzoneProps) {
  const [isDragging, setIsDragging] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);

  function handleDrop(e: React.DragEvent<HTMLDivElement>) {
    e.preventDefault();
    e.stopPropagation();
    setIsDragging(false);
    const dropped = e.dataTransfer.files?.[0];
    if (dropped) {
      onFileSelect(dropped);
    }
  }

  function handlePaste(e: React.ClipboardEvent<HTMLDivElement>) {
    const items = e.clipboardData?.items;
    if (!items) return;
    for (const item of Array.from(items)) {
      if (item.kind === 'file') {
        const pasted = item.getAsFile();
        if (pasted) {
          e.preventDefault();
          if (makePasteFileName && pasted.type.startsWith('image/')) {
            const renamed = new File([pasted], makePasteFileName(pasted.type), {
              type: pasted.type,
            });
            onFileSelect(renamed);
          } else {
            onFileSelect(pasted);
          }
          return;
        }
      }
    }
  }

  const existingFileName = existingPath ? extractFileName(existingPath) : null;

  if (variant === 'tall') {
    return (
      <div
        tabIndex={0}
        data-testid={testId}
        onClick={() => inputRef.current?.click()}
        onDragOver={(e) => {
          e.preventDefault();
          e.stopPropagation();
          setIsDragging(true);
        }}
        onDragLeave={(e) => {
          e.preventDefault();
          e.stopPropagation();
          setIsDragging(false);
        }}
        onDrop={handleDrop}
        onPaste={handlePaste}
        className={`mt-3 flex cursor-pointer flex-col items-center justify-center rounded-lg border-2 border-dashed px-4 py-5 text-center transition-colors focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20 ${
          isDragging
            ? 'border-blue-500 bg-blue-50/60'
            : 'border-slate-300 bg-white hover:border-blue-400 hover:bg-blue-50/20'
        }`}
      >
        <Upload className="h-5 w-5 text-blue-600" />
        {titleText && (
          <span className="mt-1.5 text-xs font-semibold text-slate-800">{titleText}</span>
        )}
        <span className="mt-0.5 text-[11px] text-slate-500">{hintText}</span>
        <input
          ref={inputRef}
          type="file"
          accept={accept}
          data-testid={inputTestId}
          onChange={(e) => {
            const picked = e.target.files?.[0];
            if (picked) onFileSelect(picked);
            e.target.value = '';
          }}
          className="hidden"
        />
      </div>
    );
  }

  return (
    <div
      tabIndex={0}
      data-testid={testId}
      onDragOver={(e) => {
        e.preventDefault();
        e.stopPropagation();
        setIsDragging(true);
      }}
      onDragLeave={(e) => {
        e.preventDefault();
        e.stopPropagation();
        setIsDragging(false);
      }}
      onDrop={handleDrop}
      onPaste={handlePaste}
      className={`flex flex-wrap items-center gap-2 rounded-md border border-dashed p-2.5 transition-colors focus:border-blue-500 focus:outline-none focus:ring-2 focus:ring-blue-500/20 ${
        isDragging
          ? 'border-blue-500 bg-blue-50/60'
          : 'border-slate-300 bg-slate-50/70 hover:border-blue-400'
      }`}
    >
      <label className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50">
        <Upload className="h-3.5 w-3.5 text-blue-600" />
        <span>{chooseLabel}</span>
        <input
          ref={inputRef}
          type="file"
          accept={accept}
          data-testid={inputTestId}
          className="hidden"
          onChange={(e) => {
            const picked = e.target.files?.[0];
            if (picked) onFileSelect(picked);
            e.target.value = '';
          }}
        />
      </label>

      {file ? (
        <div className="flex min-w-0 flex-1 items-center justify-between gap-2 text-xs text-slate-800">
          <span className="truncate font-mono font-medium text-emerald-700" title={file.name}>
            {file.name} ({formatSize(file.size)})
          </span>
          {onClear && (
            <button
              type="button"
              onClick={onClear}
              className="inline-flex shrink-0 items-center gap-0.5 text-rose-600 hover:underline"
            >
              <X className="h-3 w-3" />
              <span>{clearLabel}</span>
            </button>
          )}
        </div>
      ) : existingPath && existingFileName ? (
        <div className="flex min-w-0 flex-1 items-center justify-between gap-2 text-xs">
          <button
            type="button"
            title={existingPath}
            onClick={() => onOpenExisting?.(existingPath)}
            className="inline-flex min-w-0 items-center gap-1 font-mono font-medium text-blue-600 hover:underline"
          >
            <Paperclip className="h-3 w-3 shrink-0" />
            <span className="truncate">{existingFileName}</span>
          </button>
          {onClear && (
            <button
              type="button"
              onClick={onClear}
              className="inline-flex shrink-0 items-center gap-0.5 text-rose-600 hover:underline"
            >
              <X className="h-3 w-3" />
              <span>{clearLabel}</span>
            </button>
          )}
        </div>
      ) : (
        <span className="text-[11px] text-slate-500">{hintText}</span>
      )}
    </div>
  );
}

import React from 'react';
import { AlertCircle, CheckCircle2, X } from 'lucide-react';

export interface ToastAction {
  label: string;
  onClick: () => void;
}

export interface ToastMessage {
  id: string;
  text: string;
  variant?: 'success' | 'error';
  action?: ToastAction;
}

interface ToastContainerProps {
  toasts: ToastMessage[];
  onDismiss: (id: string) => void;
}

function formatToastText(raw: string): { text: string; isError: boolean } {
  let text = raw.trim();
  let isError = false;
  if (text.startsWith('{') && text.endsWith('}')) {
    try {
      const parsed = JSON.parse(text);
      if (typeof parsed.message === 'string') {
        text = parsed.message;
        isError = true;
      } else if (typeof parsed.error === 'string') {
        text = parsed.error;
        isError = true;
      }
    } catch {
      // keep original text
    }
  }
  if (
    /required|failed|error|invalid|already exists|insufficient|not found|請填寫|請先|請選擇|請為|失敗|錯誤|不足/i.test(
      text
    )
  ) {
    isError = true;
  }
  return { text, isError };
}

export function ToastContainer({ toasts, onDismiss }: ToastContainerProps) {
  if (toasts.length === 0) return null;
  return (
    <div className="fixed bottom-16 right-6 z-[100] flex flex-col gap-2" data-testid="toast-container">
      {toasts.map((toast) => {
        const formatted = formatToastText(toast.text);
        const isError = toast.variant === 'error' || formatted.isError;
        return (
          <div
            key={toast.id}
            className={`flex items-center gap-2.5 rounded-lg border border-slate-200 border-l-4 ${
              isError ? 'border-l-rose-600 bg-rose-50/95 text-rose-950' : 'border-l-blue-600 bg-white text-slate-800'
            } px-3.5 py-2.5 text-xs font-medium shadow-md`}
          >
            {isError ? (
              <AlertCircle className="h-4 w-4 shrink-0 text-rose-600" />
            ) : (
              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-600" />
            )}
            <span>{formatted.text}</span>
            {toast.action && (
              <button
                type="button"
                data-testid="toast-action-btn"
                onClick={() => {
                  toast.action?.onClick();
                  onDismiss(toast.id);
                }}
                className="ml-1 inline-flex shrink-0 items-center rounded border border-blue-200 bg-blue-50 px-2 py-0.5 text-[11px] font-semibold text-blue-700 hover:bg-blue-100"
              >
                {toast.action.label}
              </button>
            )}
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="ml-2 text-slate-400 hover:text-slate-700"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}

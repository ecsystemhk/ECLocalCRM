import React, { useMemo, useState } from 'react';
import { ArrowDown, ArrowUp, ArrowUpDown } from 'lucide-react';

export interface DenseTableColumn<T> {
  key: string;
  header: string;
  sortable?: boolean;
  align?: 'left' | 'right';
  nowrap?: boolean;
  className?: string;
  sortValue?: (row: T) => string | number;
  render: (row: T) => React.ReactNode;
}

interface DenseTableProps<T> {
  rows: T[];
  columns: DenseTableColumn<T>[];
  rowKey: (row: T) => string | number;
  selectedRowKey?: string | number | null;
  onRowClick?: (row: T) => void;
  defaultSortKey?: string | null;
  defaultSortDir?: 'asc' | 'desc';
  testId?: string;
  emptyMessage?: string;
}

export function DenseTable<T>({
  rows,
  columns,
  rowKey,
  selectedRowKey,
  onRowClick,
  defaultSortKey = null,
  defaultSortDir = 'asc',
  testId = 'dense-table',
  emptyMessage,
}: DenseTableProps<T>) {
  const [sortKey, setSortKey] = useState<string | null>(defaultSortKey);
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>(defaultSortDir);

  const sortedRows = useMemo(() => {
    if (!sortKey) return rows;
    const col = columns.find((c) => c.key === sortKey);
    if (!col || !col.sortValue) return rows;
    const getter = col.sortValue;
    return [...rows].sort((a, b) => {
      const va = getter(a);
      const vb = getter(b);
      if (va < vb) return sortDir === 'asc' ? -1 : 1;
      if (va > vb) return sortDir === 'asc' ? 1 : -1;
      return 0;
    });
  }, [rows, columns, sortKey, sortDir]);

  function toggleSort(key: string) {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortKey(key);
      setSortDir('asc');
    }
  }

  return (
    <div className="overflow-x-auto rounded-lg border border-slate-200/80 bg-white shadow-sm">
      <table className="w-full border-collapse text-left text-xs" data-testid={testId}>
        <thead>
          <tr className="border-b border-slate-200 bg-slate-50/80 text-slate-600">
            {columns.map((col) => {
              const isSorted = sortKey === col.key;
              return (
                <th
                  key={col.key}
                  className={`whitespace-nowrap px-2.5 py-2.5 font-medium first:pl-3.5 last:pr-3.5 ${
                    col.align === 'right' ? 'text-right' : 'text-left'
                  }`}
                >
                  {col.sortable && col.sortValue ? (
                    <button
                      type="button"
                      data-testid={`sort-col-${col.key}`}
                      onClick={() => toggleSort(col.key)}
                      className="inline-flex items-center gap-1 font-medium text-slate-700 hover:text-blue-600"
                    >
                      <span>{col.header}</span>
                      {isSorted ? (
                        sortDir === 'asc' ? (
                          <ArrowUp className="h-3 w-3 text-blue-600" />
                        ) : (
                          <ArrowDown className="h-3 w-3 text-blue-600" />
                        )
                      ) : (
                        <ArrowUpDown className="h-3 w-3 text-slate-400" />
                      )}
                    </button>
                  ) : (
                    col.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody className="divide-y divide-slate-200/80 bg-white">
          {sortedRows.length === 0 && emptyMessage ? (
            <tr>
              <td
                colSpan={columns.length}
                className="px-4 py-8 text-center text-xs text-slate-500"
              >
                {emptyMessage}
              </td>
            </tr>
          ) : (
            sortedRows.map((row) => {
              const key = rowKey(row);
              const isSelected =
                selectedRowKey !== undefined && selectedRowKey !== null && key === selectedRowKey;
              return (
                <tr
                  key={key}
                  data-testid={`table-row-${key}`}
                  data-selected={isSelected ? 'true' : undefined}
                  aria-selected={isSelected ? true : undefined}
                  onClick={onRowClick ? () => onRowClick(row) : undefined}
                  className={`transition-colors ${
                    isSelected
                      ? 'bg-blue-50/90 shadow-[inset_4px_0_0_0_#2563eb] hover:bg-blue-100/70'
                      : 'hover:bg-blue-50/40'
                  } ${onRowClick ? 'cursor-pointer' : ''}`}
                >
                  {columns.map((col) => (
                    <td
                      key={col.key}
                      className={`px-2.5 py-2.5 text-slate-800 first:pl-3.5 last:pr-3.5 ${
                        col.nowrap ? 'whitespace-nowrap' : ''
                      } ${col.align === 'right' ? 'text-right' : 'text-left'} ${col.className ?? ''}`}
                    >
                      {col.render(row)}
                    </td>
                  ))}
                </tr>
              );
            })
          )}
        </tbody>
      </table>
    </div>
  );
}

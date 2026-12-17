import React from 'react';

interface CompanyAvatarProps {
  name: string;
  size?: 'sm' | 'md';
}

const AVATAR_PALETTES = [
  'bg-blue-100 text-blue-700 border-blue-200',
  'bg-emerald-100 text-emerald-700 border-emerald-200',
  'bg-indigo-100 text-indigo-700 border-indigo-200',
  'bg-amber-100 text-amber-800 border-amber-200',
  'bg-slate-200 text-slate-800 border-slate-300',
  'bg-cyan-100 text-cyan-800 border-cyan-200',
];

function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase() || 'EC';
}

function getPalette(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i += 1) {
    hash = name.charCodeAt(i) + ((hash << 5) - hash);
  }
  return AVATAR_PALETTES[Math.abs(hash) % AVATAR_PALETTES.length];
}

export function CompanyAvatar({ name, size = 'sm' }: CompanyAvatarProps) {
  const sizeClass = size === 'md' ? 'h-9 w-9 text-xs' : 'h-7 w-7 text-[11px]';
  return (
    <span
      className={`inline-flex shrink-0 items-center justify-center rounded-full border font-mono font-semibold ${sizeClass} ${getPalette(
        name
      )}`}
      aria-hidden="true"
    >
      {getInitials(name)}
    </span>
  );
}

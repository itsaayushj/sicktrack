import React from 'react';

const Svg = ({ children, fill = false }: { children: React.ReactNode; fill?: boolean }) => (
  <svg width="1em" height="1em" viewBox="0 0 24 24" fill={fill ? 'currentColor' : 'none'} stroke={fill ? 'none' : 'currentColor'} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {children}
  </svg>
);

export const Play = () => <Svg fill><path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z" /></Svg>;
export const Pause = () => <Svg fill><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></Svg>;
export const Reset = () => <Svg><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" /></Svg>;
export const Skip = () => <Svg><path d="M5 5l10 7-10 7z" fill="currentColor" /><path d="M19 5v14" /></Svg>;
export const Calendar = () => <Svg><rect x="3" y="4" width="18" height="18" rx="2" /><path d="M16 2v4M8 2v4M3 10h18" /></Svg>;
export const Chevron = () => <Svg><path d="M6 9l6 6 6-6" /></Svg>;
export const Back = () => <Svg><path d="M19 12H5M12 19l-7-7 7-7" /></Svg>;
export const Chart = () => <Svg><path d="M3 3v18h18" /><path d="M7 15l4-4 3 3 5-6" /></Svg>;
export const Close = () => <Svg><path d="M18 6L6 18M6 6l12 12" /></Svg>;
export const Plus = () => <Svg><path d="M12 5v14M5 12h14" /></Svg>;

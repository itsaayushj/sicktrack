import React, { useEffect, useRef, useState } from 'react';
import { Chevron } from './Icons';

type Value = string | number;

/** Small dropdown used wherever the user needs to jump to another week / year. */
export function Menu<T extends Value>({ value, options, onChange, label }: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false);
    document.addEventListener('pointerdown', away);
    document.addEventListener('keydown', esc);
    return () => {
      document.removeEventListener('pointerdown', away);
      document.removeEventListener('keydown', esc);
    };
  }, [open]);

  const current = options.find(o => o.value === value);
  return (
    <div className="menu" ref={ref}>
      <button className="menu-btn" aria-label={label} aria-haspopup="listbox" aria-expanded={open} onClick={() => setOpen(!open)}>
        {current?.label ?? value}
        <Chevron />
      </button>
      {open && (
        <ul className="menu-list" role="listbox" aria-label={label}>
          {options.map(o => (
            <li key={o.value}>
              <button role="option" aria-selected={o.value === value} className={o.value === value ? 'active' : ''} onClick={() => { onChange(o.value); setOpen(false); }}>
                {o.label}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

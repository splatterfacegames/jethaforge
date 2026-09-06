import type { HTMLAttributes, ReactNode } from "react";

export interface ToolbarProps extends HTMLAttributes<HTMLDivElement> {
  label: string;
  children: ReactNode;
}

export function Toolbar({ label, children, className = "", ...props }: ToolbarProps) {
  return (
    <div className={`atelier-toolbar ${className}`.trim()} role="toolbar" aria-label={label} {...props}>
      {children}
    </div>
  );
}

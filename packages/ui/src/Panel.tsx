import type { HTMLAttributes, ReactNode } from "react";

export interface PanelProps extends HTMLAttributes<HTMLElement> {
  id: string;
  title: string;
  children: ReactNode;
  toolbar?: ReactNode;
}

export function Panel({ id, title, children, toolbar, className = "", ...props }: PanelProps) {
  return (
    <section className={`atelier-panel ${className}`.trim()} aria-labelledby={`${id}-title`} {...props}>
      <header className="atelier-panel__header">
        <h2 id={`${id}-title`}>{title}</h2>
        {toolbar ? <div className="atelier-panel__tools">{toolbar}</div> : null}
      </header>
      <div className="atelier-panel__body">{children}</div>
    </section>
  );
}

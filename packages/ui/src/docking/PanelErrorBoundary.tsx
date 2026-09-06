import { Component, type ErrorInfo, type ReactNode } from "react";
import { Button } from "../Controls";

/** Keep a failed panel isolated until the user explicitly retries its content. */
export class PanelErrorBoundary extends Component<{ panelId: string; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(`Panel ${this.props.panelId} failed to render`, error, info);
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return <div className="atelier-panel-error" role="alert">
      <p>Panel unavailable</p>
      <Button type="button" variant="secondary" size="sm" onClick={() => this.setState({ failed: false })}>Retry panel</Button>
    </div>;
  }
}

import { useQueryErrorResetBoundary } from "@tanstack/react-query";
import { Component, type ReactNode } from "react";
import { Button } from "../ui";
import styles from "./App.module.css";

/** One broken page must not take the window with it, and a broken window must say so. */
export function Mishap({ children }: { children: ReactNode }) {
  // Without this, the same failed answer would come back out of the cache.
  const { reset } = useQueryErrorResetBoundary();
  return <Boundary onAgain={reset}>{children}</Boundary>;
}

class Boundary extends Component<{ children: ReactNode; onAgain: () => void }, { broken: boolean }> {
  state = { broken: false };

  static getDerivedStateFromError() {
    return { broken: true };
  }

  again = () => {
    this.props.onAgain();
    this.setState({ broken: false });
  };

  render() {
    if (!this.state.broken) return this.props.children;
    return (
      <div className={styles.mishap} role="alert">
        <h1>This page did not open</h1>
        <p>Nothing you said is lost. Open it again, or quit Talx and start it once more.</p>
        <Button onClick={this.again}>Open it again</Button>
      </div>
    );
  }
}

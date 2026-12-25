import { Component, type ReactNode } from "react";
import { Button } from "../ui";
import styles from "./App.module.css";

/** One broken page must not take the window with it. */
export class Mishap extends Component<{ children: ReactNode }, { broken: boolean }> {
  state = { broken: false };

  static getDerivedStateFromError() {
    return { broken: true };
  }

  render() {
    if (!this.state.broken) return this.props.children;
    return (
      <div className={styles.mishap} role="alert">
        <h1>This page did not open</h1>
        <p>Nothing you said is lost. Open it again, or go on with another page.</p>
        <Button onClick={() => this.setState({ broken: false })}>Open it again</Button>
      </div>
    );
  }
}

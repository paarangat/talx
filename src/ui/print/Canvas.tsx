import { type CSSProperties, useEffect, useRef } from "react";
import styles from "./Canvas.module.css";
import { onColors } from "./draw";

interface Props {
  /** Must keep its identity while nothing changed; the canvas is redrawn when it does. */
  draw: (canvas: HTMLCanvasElement) => void;
  height?: number | string;
  /** Without one the drawing is decoration and hidden from screen readers. */
  label?: string;
  className?: string;
}

/** A still drawing that stays right when the window, the theme or the contrast changes. */
export function Canvas({ draw, height, label, className }: Props) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const redraw = () => draw(canvas);
    redraw();
    const size = new ResizeObserver(redraw);
    size.observe(canvas);
    const stop = onColors(redraw);
    return () => {
      size.disconnect();
      stop();
    };
  }, [draw]);
  const style: CSSProperties | undefined = height === undefined ? undefined : { height };
  const named = label ? ({ role: "img", "aria-label": label } as const) : ({ "aria-hidden": true } as const);
  return (
    <span className={`${styles.box} ${className ?? ""}`} style={style} {...named}>
      <canvas ref={ref} className={styles.canvas} />
    </span>
  );
}

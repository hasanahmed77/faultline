import { useEffect, useRef, useState } from "react";

import { isOnItsWay, look, type Message, type View } from "./view.ts";
import { Cluster } from "./wasm/faultline_web.js";

export const SERVERS = 5;
const LOSS_PERCENT = 5;
/** A tab in the background gets no frames. Without a limit, it would jump ahead when it comes back. */
const LONGEST_FRAME = 100;
const LOG_LENGTH = 50;

export type LogLine = { key: number; seconds: number; server: number | undefined; text: string };

/**
 * Runs a cluster, and draws it again on every frame.
 *
 * The cluster lives on the Rust side and changes in place, which React can't see. So each frame copies what
 * the page needs into React's state.
 *
 * @param speed 1 is real time, and 0 stands still.
 */
export function useCluster(seed: number, speed: number) {
  const cluster = useRef<Cluster>(null);
  const currentSpeed = useRef(speed);
  const [run, setRun] = useState(0);
  const [view, setView] = useState<View>();
  const [log, setLog] = useState<LogLine[]>([]);

  useEffect(() => {
    currentSpeed.current = speed;
  }, [speed]);

  useEffect(() => {
    const mine = new Cluster(seed, SERVERS, LOSS_PERCENT);
    cluster.current = mine;
    setView(look(mine, SERVERS, []));
    setLog([]);

    let key = 0;
    let messages: Message[] = [];
    let last = performance.now();
    let frame = requestAnimationFrame(function draw(now) {
      const passed = Math.min(Math.max(now - last, 0), LONGEST_FRAME);
      last = now;
      mine.advance(Math.round(passed * 1000 * currentSpeed.current));

      const lines = mine.takeNews().map((news) => {
        const { seconds, server, text } = news;
        news.free();
        return { key: key++, seconds, server, text };
      });
      if (lines.length > 0) {
        setLog((log) => [...lines.reverse(), ...log].slice(0, LOG_LENGTH));
      }
      const sent = mine.takeMessages().map((message) => {
        const { from, to, kind, sent, arrives } = message;
        message.free();
        return { key: key++, from, to, kind, sent, arrives };
      });
      if (lines.length > 0 || currentSpeed.current > 0) {
        const seconds = mine.seconds();
        messages = [...messages, ...sent].filter((message) => isOnItsWay(message, seconds));
        setView(look(mine, SERVERS, messages));
      }
      frame = requestAnimationFrame(draw);
    });

    return () => {
      cancelAnimationFrame(frame);
      cluster.current = null;
      // Memory on the Rust side isn't garbage collected.
      mine.free();
    };
  }, [seed, run]);

  return {
    view,
    log,
    crash: (server: number) => cluster.current?.crash(server),
    restart: (server: number) => cluster.current?.restart(server),
    save: (balance: string) => cluster.current?.save(balance),
    read: () => cluster.current?.read(),
    startAgain: () => setRun((run) => run + 1),
  };
}

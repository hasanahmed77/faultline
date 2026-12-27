import { useEffect, useRef, useState } from "react";

import { follow, type Progress } from "./guide.ts";
import { begin, type Start } from "./start.ts";
import { isOnItsWay, look, type Message, pace, type View } from "./view.ts";
import { type Cluster, State } from "./wasm/faultline_web.js";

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
 * @param speed 1 is real time, and 0 stands still. "auto" slows down when there's something to see.
 */
export function useCluster(start: Start, speed: number | "auto") {
  const cluster = useRef<Cluster>(null);
  const currentSpeed = useRef(speed);
  /** Where the visitor wants to go in time, until the next frame takes them there. */
  const target = useRef<number>(null);
  const [view, setView] = useState<View>();
  const [log, setLog] = useState<LogLine[]>([]);
  /** How far the visitor got with the guide. */
  const [progress, setProgress] = useState<Progress>(0);
  /** What's wrong with the link that this run came from. */
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    currentSpeed.current = speed;
  }, [speed]);

  useEffect(() => {
    const { cluster: mine, problem } = begin(start, SERVERS, LOSS_PERCENT);
    cluster.current = mine;
    target.current = null;
    setView(look(mine, SERVERS, []));
    setLog([]);
    setProgress(0);
    setProblem(problem);

    let steps: Progress = 0;
    // Messages also go to the visitor, who is no server and can't crash.
    const isDown = (receiver: number) => receiver < SERVERS && mine.state(receiver) === State.Down;
    let key = 0;
    let messages: Message[] = [];
    let last = performance.now();
    let frame = requestAnimationFrame(function draw(now) {
      const passed = Math.min(Math.max(now - last, 0), LONGEST_FRAME);
      last = now;
      const rate = currentSpeed.current === "auto" ? pace(messages, isDown) : currentSpeed.current;
      const hasJumped = target.current !== null;
      if (target.current === null) {
        mine.advance(Math.round(passed * 1000 * rate));
      } else {
        // Now the cluster tells everything again, from the start of the run.
        mine.seek(target.current);
        target.current = null;
        messages = [];
        steps = 0;
      }

      const lines = mine.takeNews().map((news) => {
        const { seconds, server, topic, text } = news;
        news.free();
        steps = follow(steps, topic);
        return { key: key++, seconds, server, text };
      });
      if (lines.length > 0 || hasJumped) {
        setLog((log) => [...lines.reverse(), ...(hasJumped ? [] : log)].slice(0, LOG_LENGTH));
      }
      const sent = mine.takeMessages().map((message) => {
        const { from, to, kind, sent, arrives } = message;
        message.free();
        return { key: key++, from, to, kind, sent, arrives };
      });
      if (lines.length > 0 || hasJumped || rate > 0) {
        const seconds = mine.seconds();
        messages = [...messages, ...sent].filter((message) => isOnItsWay(message, seconds));
        setView(look(mine, SERVERS, messages));
        setProgress(steps);
      }
      frame = requestAnimationFrame(draw);
    });

    return () => {
      cancelAnimationFrame(frame);
      cluster.current = null;
      // Memory on the Rust side isn't garbage collected.
      mine.free();
    };
  }, [start]);

  return {
    view,
    log,
    progress,
    problem,
    crash: (server: number) => cluster.current?.crash(server),
    restart: (server: number) => cluster.current?.restart(server),
    cutOff: (server: number) => cluster.current?.cutOff(server),
    reconnect: (server: number) => cluster.current?.reconnect(server),
    seek: (seconds: number) => {
      target.current = seconds;
      // Show it right away. Otherwise React puts the slider back to the old time until the next frame, and the
      // browser's last event of a drag would report that as the visitor's choice.
      setView((view) => view && { ...view, seconds });
    },
    save: (balance: string) => cluster.current?.save(balance),
    read: () => cluster.current?.read(),
    link: () => cluster.current?.link(),
  };
}

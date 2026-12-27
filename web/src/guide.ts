// The three steps that show what this database is for. Which one is next follows from what has happened, so
// going back in time takes the guide back too.

import { Topic } from "./wasm/faultline_web.js";

/** How many steps are done. */
export type Progress = 0 | 1 | 2 | 3;

export const STEPS = ["Save some money", "Kill the leader", "Is it still there?"];

/** Works out the progress after one more piece of news. */
export function follow(progress: Progress, topic: Topic): Progress {
  if (progress === 0 && topic === Topic.Saved) return 1;
  if (progress === 1 && topic === Topic.LeaderCrashed) return 2;
  if (progress === 2 && topic === Topic.Balance) return 3;
  return progress;
}

/** What to click next, if anything. */
export type Next = "save" | "leader" | "read" | undefined;

/** Says what to do now, or what to wait for. */
export function advise(progress: Progress, now: { hasLeader: boolean; isWaiting: boolean; isReplay: boolean }): { text: string; next: Next } {
  if (now.isReplay) {
    // Everything that was clicked is about to happen by itself.
    return { text: "You're watching something that already happened. Click anything to change what follows.", next: undefined };
  }
  if (progress === 3) {
    return { text: "The leader died, and your money is still there, because the others had a copy.", next: undefined };
  }
  if (!now.hasLeader) {
    const why = progress === 2 ? "The others noticed that the leader went quiet." : "Nobody is in charge yet.";
    return { text: `${why} They're voting for a new leader.`, next: undefined };
  }
  switch (progress) {
    case 0:
      return now.isWaiting
        ? { text: "The white diamond is your request. When the leader gets it, blue squares take copies to the others.", next: undefined }
        : { text: "Press Save. The leader, in the bright circle, makes sure that the others get a copy.", next: "save" };
    case 1:
      return { text: "Click the bright circle. That's like pulling its plug.", next: "leader" };
    case 2:
      return now.isWaiting
        ? { text: "Asking the new leader…", next: undefined }
        : { text: "There's a new leader. Press Read to ask it for your balance.", next: "read" };
  }
}

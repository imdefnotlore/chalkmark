import { useCallback, useRef, useState } from "react";
import type { Reply } from "../board/types";
import { askDesktop, isConnected, stopAsking, Stopped } from "../bridge/bridge";
import { actions, getState, uid } from "../store";
import { applyCheck, applyLesson, findQuestion, hasWork, takePicture, typedWork } from "./apply";
import { checkWork, giveHint, teach, TeacherError } from "./client";
import type { Settings } from "./settings";

export type Job = "check" | "hint" | "explain" | "answer";
export interface Problem {
  text: string;
  needsKey: boolean;
}

const STRIP = 440;

export const usesDesktop = (settings: Settings, connected = isConnected()) =>
  connected && (settings.use === "desktop" || !settings.key);

export function useTeacher(settings: Settings) {
  const [jobs, setJobs] = useState<Record<string, { job: Job; desktop: boolean }>>({});
  const [problems, setProblems] = useState<Record<string, Problem>>({});
  const busy = useRef(new Set<string>());

  const run = useCallback(async (id: string, job: Job, desktop: boolean, work: () => Promise<void>) => {
    if (busy.current.has(id)) return true;
    busy.current.add(id);
    setJobs((all) => ({ ...all, [id]: { job, desktop } }));
    setProblems(({ [id]: _, ...rest }) => rest);
    try {
      await work();
      return true;
    } catch (error) {
      if (error instanceof Stopped) return true;
      const problem =
        error instanceof TeacherError
          ? { text: error.message, needsKey: error.needsKey }
          : { text: "Something went wrong. Try again.", needsKey: false };
      setProblems((all) => ({ ...all, [id]: problem }));
      return false;
    } finally {
      busy.current.delete(id);
      setJobs(({ [id]: _, ...rest }) => rest);
    }
  }, []);

  const check = useCallback(
    (id: string, reading?: string) => {
      const desktop = usesDesktop(settings);
      return run(id, "check", desktop, async () => {
        const seen = findQuestion(id);
        if (!seen) return;
        if (!hasWork(seen.board, id)) {
          throw new TeacherError("There's nothing to mark yet. Write your answer under the question first.");
        }
        if (desktop) return askDesktop({ id, job: "check", asked: "", reading });
        const shot = takePicture(seen, false);
        const reply = await checkWork(settings, {
          question: seen.question.text,
          typed: typedWork(seen.board, id),
          reading,
          picture: shot.image,
          width: shot.width,
          height: shot.height,
        });
        applyCheck(seen, shot.scale, { ...reply, reading: reading ?? reply.reading });
      });
    },
    [run, settings],
  );

  const respond = useCallback(
    (id: string, kind: Reply["kind"], asked: string) => {
      const desktop = usesDesktop(settings);
      return run(id, kind, desktop, async () => {
        const seen = findQuestion(id);
        if (!seen) return;
        if (desktop) return askDesktop({ id, job: kind, asked });
        const { board, row, question } = seen;
        if (kind === "hint") {
          const reply = await giveHint(settings, question.text, takePicture(seen, true).image);
          actions.addReply(board.id, id, { id: uid(), kind, asked, text: reply.text }, [], 0);
          return;
        }
        const shot = takePicture(seen, true, STRIP);
        const reply = await teach(settings, {
          question: question.text,
          asked,
          picture: shot.image,
          width: shot.width,
          top: Math.round((row.height + 10) * shot.scale),
          bottom: Math.round((row.height + STRIP - 10) * shot.scale),
        });
        applyLesson(seen, shot.scale, STRIP, { kind, asked, ...reply });
      });
    },
    [run, settings],
  );

  const checkAll = useCallback(async () => {
    const { board } = getState();
    const waiting = board.questions
      .filter((question) => hasWork(board, question.id) && (!question.result || question.result.stale))
      .map((question) => question.id);
    if (usesDesktop(settings)) {
      await Promise.all(waiting.map((id) => check(id)));
      return;
    }
    const worker = async () => {
      for (let id = waiting.shift(); id; id = waiting.shift()) if (!(await check(id))) return;
    };
    await Promise.all([worker(), worker()]);
  }, [check, settings]);

  return { jobs, problems, check, respond, checkAll, stop: stopAsking };
}

export type Teacher = ReturnType<typeof useTeacher>;

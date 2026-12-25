import Anthropic from "@anthropic-ai/sdk";
import { betaZodOutputFormat } from "@anthropic-ai/sdk/helpers/beta/zod";
import type { z } from "zod";
import { CheckSchema, LessonSchema, QuestionsSchema } from "./schemas";
import type { Settings } from "./settings";

export class TeacherError extends Error {
  constructor(
    message: string,
    readonly needsKey = false,
  ) {
    super(message);
  }
}

const VOICE = `You are a school teacher marking work on a blackboard. Speak to the student directly, in plain words and short sentences. Be kind and exact. Write maths with ordinary characters such as x², √, ×, ÷, ½ and ≤, never LaTeX or Markdown.`;

const DRAWING = `You can also draw on the board. Drawings use absolute pixel coordinates in the image you were given, with the origin at the top left. For circle, rect, line and arrow, (x1, y1) and (x2, y2) are opposite corners or the two ends; an arrow points at its second end. Text is handwriting: (x, y) is its top left, size is its height in pixels (24 to 30 reads well), each character is about half its size wide, and it does not wrap, so break long lines with a newline and keep everything inside the image.`;

const CHECK = `${VOICE}

You are given a question and a picture of its part of the board, with the student's handwritten or typed working under it. Work the question out yourself first, then mark what the student wrote.

reading: exactly what the student wrote as their answer and key steps, mistakes included. Never correct it here.
verdict: "correct" when the final answer is right (an equivalent form counts unless the question asks for a particular one), "partly" when it is incomplete or a sound method slips, "wrong" when the answer is wrong, "unreadable" when you cannot tell what it says, "blank" when there is no attempt.
note: at most three sentences. For a mistake, name the first line that goes wrong and what happened there, without giving the final answer. For a correct answer, say briefly what was done well.

${DRAWING}
When there is a mistake, draw one circle around the first place it goes wrong, and at most one short text or arrow beside it on empty board. Use pink or yellow. Draw nothing when the work is correct, blank or unreadable. Never cover the student's writing.`;

const HINT = `${VOICE}

You are given a question and a picture of the student's part of the board. Give one nudge towards the next step, in at most two sentences. Never give the answer or do the step for them. Return no drawings.`;

const LESSON = `${VOICE}

You are given a question and a picture of its part of the board. The bottom of the picture is an empty strip for you. Answer what the student asks. If they ask for an explanation, work through the question step by step in that strip as a teacher would: a few short lines of working, and a simple labelled diagram whenever it helps. Leave clear space between lines (about 1.5 times the text size) and between the working and the diagram, so nothing overlaps. Use white for working, yellow for the point that matters, and other colours to match parts of a diagram.

text: the explanation to read alongside the board, at most five short sentences.

${DRAWING}
Draw only inside the empty strip.`;

const SETTER = `${VOICE}

You write questions for a student to work through on a blackboard. Each question stands on its own, fits in one or two lines, has a definite answer and needs no picture. Do not number them or include answers.`;

const READER = `Copy every question from the picture, in order, one entry for each question or lettered part. Repeat any shared information a part needs so it stands on its own. Leave out numbering, marks and page furniture. Write maths with ordinary characters such as x², √, × and ½, never LaTeX. If a question depends on a diagram, describe the diagram in a few words inside the question. Return an empty list if there are no questions.`;

export interface Picture {
  data: string;
  type: "image/png" | "image/jpeg";
}

function explain(error: unknown): TeacherError {
  if (error instanceof TeacherError) return error;
  if (error instanceof Anthropic.AuthenticationError) {
    return new TeacherError("That API key was turned down. Check it in settings.", true);
  }
  if (error instanceof Anthropic.PermissionDeniedError || error instanceof Anthropic.NotFoundError) {
    return new TeacherError("Your API key can't use this model. Pick another one in settings.", true);
  }
  if (error instanceof Anthropic.RateLimitError) {
    return new TeacherError("Too many requests for your API key right now. Wait a minute, then try again.");
  }
  if (error instanceof Anthropic.APIUserAbortError) return new TeacherError("Stopped.");
  if (error instanceof Anthropic.APIConnectionError) {
    return new TeacherError("Couldn't reach the teacher. Check your internet connection and try again.");
  }
  if (error instanceof Anthropic.BadRequestError && /credit balance/i.test(error.message)) {
    return new TeacherError("Your API account is out of credit. Add some in the Claude Console.");
  }
  if (error instanceof Anthropic.APIError) {
    return new TeacherError(`The teacher couldn't answer (error ${error.status ?? "unknown"}). Try again in a moment.`);
  }
  return new TeacherError("The answer came back garbled. Try again.");
}

async function ask<T extends z.ZodType>(
  settings: Settings,
  schema: T,
  system: string,
  text: string,
  picture?: Picture,
): Promise<z.infer<T>> {
  if (!settings.key) throw new TeacherError("Add your API key so the teacher can answer.", true);
  const client = new Anthropic({ apiKey: settings.key, dangerouslyAllowBrowser: true });
  const canFallBack = !settings.model.includes("haiku");
  try {
    const message = await client.beta.messages
      .stream({
        model: settings.model,
        max_tokens: 32000,
        system,
        output_config: { effort: "medium", format: betaZodOutputFormat(schema) },
        ...(canFallBack
          ? { betas: ["server-side-fallback-2026-07-01" as const], fallbacks: "default" as const }
          : {}),
        messages: [
          {
            role: "user",
            content: [
              ...(picture
                ? [
                    {
                      type: "image" as const,
                      source: { type: "base64" as const, media_type: picture.type, data: picture.data },
                    },
                  ]
                : []),
              { type: "text" as const, text },
            ],
          },
        ],
      })
      .finalMessage();
    if (message.stop_reason === "refusal") throw new TeacherError("The teacher can't help with that one.");
    if (message.stop_reason !== "end_turn") throw new TeacherError("The answer was cut short. Try again.");
    const reply = message.content.filter((block) => block.type === "text").at(-1);
    return schema.parse(JSON.parse(reply?.text ?? ""));
  } catch (error) {
    throw explain(error);
  }
}

const levelLine = (settings: Settings) => (settings.level ? `\nThe student's level: ${settings.level}` : "");

export function checkWork(
  settings: Settings,
  input: { question: string; typed: string[]; reading?: string; picture: Picture; width: number; height: number },
) {
  const typed = input.typed.length ? `\nTyped on the board: ${JSON.stringify(input.typed)}` : "";
  const reading = input.reading
    ? `\nThe student has confirmed that their writing says this, so mark it as the answer: ${input.reading}`
    : "";
  return ask(
    settings,
    CheckSchema,
    CHECK,
    `Question: ${input.question}${typed}${reading}${levelLine(settings)}\nThe picture is ${input.width} by ${input.height} pixels.`,
    input.picture,
  );
}

export function giveHint(settings: Settings, question: string, picture: Picture) {
  return ask(settings, LessonSchema, HINT, `Question: ${question}${levelLine(settings)}`, picture);
}

export function teach(
  settings: Settings,
  input: { question: string; asked: string; picture: Picture; width: number; top: number; bottom: number },
) {
  return ask(
    settings,
    LessonSchema,
    LESSON,
    `Question: ${input.question}\nThe student asks: ${input.asked}${levelLine(settings)}\nThe picture is ${input.width} pixels wide. Your empty strip runs from y = ${input.top} to y = ${input.bottom}.`,
    input.picture,
  );
}

export async function setQuestions(settings: Settings, topic: string, count: number, difficulty: string) {
  const reply = await ask(
    settings,
    QuestionsSchema,
    SETTER,
    `Write ${count} ${difficulty} questions on: ${topic}${levelLine(settings)}`,
  );
  return reply.questions.slice(0, count);
}

export async function readWorksheet(settings: Settings, picture: Picture) {
  return (await ask(settings, QuestionsSchema, READER, "Copy the questions from this picture.", picture)).questions;
}

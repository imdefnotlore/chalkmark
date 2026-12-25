import { z } from "zod";

z.config({ jitless: true });

const color = z.enum(["white", "yellow", "pink", "blue", "green", "orange"]);
const box = { x1: z.number(), y1: z.number(), x2: z.number(), y2: z.number() };

export const DrawingSchema = z.discriminatedUnion("shape", [
  z.object({ shape: z.literal("circle"), ...box, color }),
  z.object({ shape: z.literal("rect"), ...box, color }),
  z.object({ shape: z.literal("line"), ...box, color }),
  z.object({ shape: z.literal("arrow"), ...box, color }),
  z.object({
    shape: z.literal("curve"),
    points: z.array(z.object({ x: z.number(), y: z.number() })),
    color,
  }),
  z.object({
    shape: z.literal("text"),
    x: z.number(),
    y: z.number(),
    size: z.number(),
    text: z.string(),
    color,
  }),
]);

export const CheckSchema = z.object({
  reading: z.string(),
  verdict: z.enum(["correct", "partly", "wrong", "unreadable", "blank"]),
  note: z.string(),
  drawings: z.array(DrawingSchema),
});

export const LessonSchema = z.object({
  text: z.string(),
  drawings: z.array(DrawingSchema),
});

export const QuestionsSchema = z.object({ questions: z.array(z.string()) });

export type Drawing = z.infer<typeof DrawingSchema>;
export type Check = z.infer<typeof CheckSchema>;
export type Lesson = z.infer<typeof LessonSchema>;

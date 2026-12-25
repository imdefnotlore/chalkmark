export type Point = [x: number, y: number, pressure: number];

export type ChalkColor = "white" | "yellow" | "pink" | "blue" | "green" | "orange";

export type Tool =
  | "pan"
  | "chalk"
  | "eraser"
  | "text"
  | "line"
  | "arrow"
  | "rect"
  | "ellipse";

export type Backing = "plain" | "squared" | "lined" | "dots";

export type Author = "student" | "teacher";

export type Tag = "check" | "lesson";

export interface Stroke {
  kind: "stroke";
  id: string;
  row: string;
  author: Author;
  tag?: Tag;
  color: ChalkColor;
  size: number;
  points: Point[];
}

export interface Wipe {
  kind: "wipe";
  id: string;
  row: string;
  author: Author;
  tag?: Tag;
  size: number;
  points: Point[];
}

export interface Label {
  kind: "label";
  id: string;
  row: string;
  author: Author;
  tag?: Tag;
  color: ChalkColor;
  size: number;
  x: number;
  y: number;
  text: string;
}

export type Mark = Stroke | Wipe | Label;

export type Verdict = "correct" | "partly" | "wrong" | "unreadable" | "blank";

export interface Result {
  verdict: Verdict;
  reading: string;
  note: string;
  by: "teacher" | "self";
  stale: boolean;
}

export interface Question {
  id: string;
  text: string;
  height: number;
  result: Result | null;
  replies: Reply[];
}

export interface Reply {
  id: string;
  kind: "hint" | "explain" | "answer";
  asked: string;
  text: string;
}

export interface Board {
  id: string;
  name: string;
  backing: Backing;
  questions: Question[];
  marks: Mark[];
}
